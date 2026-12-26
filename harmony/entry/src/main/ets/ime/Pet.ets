// A theme's pet (Android's PetHost, PetView, PetPlacer, PetTouch): on a corner of the keys, at the bar's end, or
// standing on the keyboard's top edge over the app. What to decode, where it goes, which frame and what a touch on it
// is are the engine's (ScenePet); here its sheets are decoded, a frame drawn when due and the touches passed on.
import { fileIo } from '@kit.CoreFileKit';
import { image } from '@kit.ImageKit';
import { display, LengthMetricsUnit, window } from '@kit.ArkUI';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { deviceInfo } from '@kit.BasicServicesKit';
import { PetBox, PetDecode, PetSize, PetSpot, ScenePet, SceneTheme, petActionsRead, petOf, petSaid, petSpotIn, petSpotSet } from 'libyoumo_ohos.so';
import { FxSettings, PET_SPOTS } from '../common/FxSettings';
import { commandName } from '../common/CommandNames';
import { CANDIDATES } from './CandidateBar';
import { KEY_EFFECTS } from './KeyEffects';
import { KeyFeedback } from './KeyFeedback';
import { KeyboardStyle, STYLE, SYSTEM_LONG_PRESS_MS } from './KeyboardStyle';
import { drawnPart, drawnRegion, hitCell } from './NoticePlace';
import { PANEL_ROOM, PanelRoom } from './PanelRoom';
import { SpokenAction, TouchGuide } from './Speech';
import { Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// the system's, as Android's ViewConfiguration has them
const SLOP_VP = 8;
const DOUBLE_TAP_MS = 300;
// pet_host::look
const FADED = 0.35;
const FADE_MS = 150;
// after the panel is shown, by when the system has placed it
const SETTLE_MS = 500;
const LIFT_SCALE = 1.12;
const LIFT_VP = 4;
const SHADOW = 'rgba(0,0,0,0.2)';
const SHADOW_INSET = 0.2;
const SHADOW_HEIGHT = 0.1;
// a click this soon after its own touch is the finger's, already taken; later, a screen reader's
const OWN_TOUCH_MS = 1000;

function nowMs(): number {
  return Date.now();
}

/** What a screen reader is told of where it stands (Android's pet_a11y_*). */
export function placeSaid(spot: PetSpot): string {
  const s = petSaid(spot);
  const across = s.across === 'left' ? '在左头' : s.across === 'right' ? '在右头' : `离左边 ${s.xPercent}%`;
  const height = s.height === 'sunk' ? '沉进候选栏' : s.height === 'standing' ? '站在键盘上' : `往上 ${s.yPercent}%`;
  return `${across}，${height}`;
}

// PetAccessibility's GESTURES, in petActionsRead's order, and Move (pet_move_*), each with what the engine calls it
const GESTURES: string[][] = [['tap', '轻点'], ['double', '双击'], ['swipe', '划一下']];
const MOVES: string[][] = [['left', '宠物往左挪'], ['right', '宠物往右挪'], ['up', '宠物往上挪'], ['down', '宠物往下挪']];
const MOVE_BACK = '宠物回到主题定的位置';

// the reader's custom actions, HarmonyOS 6.1's (API 26), as the keys' (Speech's KeyActions)
class PetActions implements AttributeModifier<CanvasAttribute> {
  private readonly actions: SpokenAction[];

  constructor(actions: SpokenAction[]) {
    this.actions = actions;
  }

  applyNormalAttribute(instance: CanvasAttribute): void {
    if (deviceInfo.sdkApiVersion >= 26) {
      instance.accessibilityCustomActions(this.actions.map((a: SpokenAction) => {
        const action: AccessibilityCustomAction = { name: a.words, onAction: a.run };
        return action;
      }));
    }
  }
}

@ObservedV2
export class PetHost {
  @Trace on: boolean = false;
  @Trace left: number = 0;
  @Trace top: number = 0;
  @Trace size: number = 0;
  @Trace scale: number = 1;
  @Trace faded: boolean = false;
  @Trace lifted: boolean = false;
  @Trace takes: boolean = false;
  @Trace said: string = '';
  // what a screen reader can have it do, while it is there for one
  @Trace offers: SpokenAction[] = [];
  // at the bar's end over the keys: its box and gap, inside the end slot (⌄ stays where it is)
  private barRoom: number = 0;
  // sunk into the bar's end, or at it over the keys: how far from the bar's start or end the words stop
  @Trace reachStart: number = 0;
  @Trace reachEnd: number = 0;
  readonly ctx: CanvasRenderingContext2D =
    new CanvasRenderingContext2D(new RenderingContextSettings(true), LengthMetricsUnit.PX);
  /** A command the user set for a gesture, run as a key's swipe runs it. */
  run: (command: string) => void = () => {};
  private pet: ScenePet | undefined = undefined;
  private sheets: Map<string, image.PixelMap> = new Map();
  private made: string = '';
  private theme: SceneTheme | undefined = undefined;
  private themeKey: string = '';
  private turn: number = 0;
  private fx: FxSettings = new FxSettings();
  private motion: boolean = true;
  private visible: boolean = false;
  private frameTimer: number = -1;
  private holdTimer: number = -1;
  private waitTimer: number = -1;
  private spots: string = '@1';
  private lowMemory: boolean = false;
  private landscape: boolean = false;
  private cursor: number[] | undefined = undefined;
  private touchedAt: number = 0;
  // the panel's size, px
  private wide: number = 0;
  private high: number = 0;
  // the panel's top on the screen, px, read as it is needed: the panel is laid out before the system places it, and
  // moves (floating) with no change to its size
  private screenTop: () => number = () => 0;

  /**
   * The system short of memory (Android's LowMemory): its sheets decoded smaller from then on, as a phone that ran short
   * once will again.
   */
  memoryLow(): void {
    if (!this.lowMemory) {
      this.lowMemory = true;
      this.refresh();
    }
  }

  /** The theme [key] read. */
  use(theme: SceneTheme, key: string, landscape: boolean): void {
    this.theme = theme;
    this.themeKey = key;
    this.landscape = landscape;
    this.refresh();
  }

  /**
   * Made anew where the theme, 宠物可以站到键盘上面 or the bar's height changed; still where 键盘动效 is off, as the key
   * effects go by it.
   */
  refresh(): void {
    const fx = Typing.settingsNow().fx;
    const motion = KEY_EFFECTS.on(fx);
    const theme = this.theme;
    const key = this.themeKey;
    this.fx = fx;
    const room = PANEL_ROOM;
    if (theme === undefined || room.bar <= 0) {
      return;
    }
    const made = `${key}:${fx.petAbove}:${room.bar}:${room.density}:${this.lowMemory}`;
    if (made !== this.made) {
      this.made = made;
      this.drop();
      const pet = petOf(theme, fx.petAbove, room.bar / room.density, room.density, this.lowMemory, SLOP_VP * room.density,
        SYSTEM_LONG_PRESS_MS, DOUBLE_TAP_MS) ?? undefined;
      PANEL_ROOM.petNeeds(pet?.roomNeeded() ?? 0);
      // the words leave it its room before it is loaded, so they never shift
      this.barRoom = pet?.barRoom() ?? 0;
      this.reachEnd = this.barRoom > 0 ? this.endSlot() + this.barRoom : 0;
      if (pet !== undefined) {
        const turn = ++this.turn;
        this.load(pet, turn).catch((e: Error) => hilog.error(DOMAIN, TAG, 'pet: %{public}s', e.message));
      }
    }
    // forgotten or restored in the app
    if (fx.petSpots !== this.spots) {
      this.place();
    }
    if (motion !== this.motion) {
      this.motion = motion;
      this.showNow();
    }
  }

  private drop(): void {
    this.turn++;
    this.cancel();
    clearTimeout(this.frameTimer);
    this.pet = undefined;
    this.sheets.forEach((m: image.PixelMap) => m.release());
    this.sheets = new Map();
    this.on = false;
    this.barRoom = 0;
    this.reachStart = 0;
    this.reachEnd = 0;
    PANEL_ROOM.petTakes(undefined);
  }

  private async load(pet: ScenePet, turn: number): Promise<void> {
    const sizes: PetSize[] = [];
    const sources: Map<string, image.ImageSource> = new Map();
    for (const s of pet.sheets()) {
      try {
        const source = image.createImageSource(s.path);
        sources.set(s.name, source);
        const size = source.getImageInfoSync().size;
        const frames = await source.getFrameCount();
        sizes.push({ name: s.name, width: size.width, height: size.height, bytes: fileIo.statSync(s.path).size, animated: frames > 1 });
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'pet sheet %{public}s: %{public}s', s.name, (e as Error).message);
        sizes.push({ name: s.name, width: 0, height: 0, bytes: 0, animated: false });
      }
    }
    const maps: Map<string, image.PixelMap> = new Map();
    for (const d of pet.plan(sizes)) {
      try {
        const options: image.DecodingOptions = { desiredSize: { width: d.width, height: d.height } };
        maps.set(d.name, await (sources.get(d.name) as image.ImageSource).createPixelMap(options));
      } catch (e) {
        hilog.warn(DOMAIN, TAG, 'pet decode %{public}s: %{public}s', d.name, (e as Error).message);
      }
    }
    sources.forEach((s: image.ImageSource) => s.release());
    if (turn !== this.turn || !pet.loaded(Array.from(maps.keys()))) {
      maps.forEach((m: image.PixelMap) => m.release());
      return;
    }
    this.hit(pet, maps);
    this.pet = pet;
    this.sheets = maps;
    this.size = pet.size();
    hilog.info(DOMAIN, TAG, 'pet: %{public}s', Array.from(maps.keys()).join(','));
    this.place();
    this.showNow();
  }

  // the cells it draws on, which take its touches
  private hit(pet: ScenePet, maps: Map<string, image.PixelMap>): void {
    const names: string[] = [];
    const widths: number[] = [];
    const heights: number[] = [];
    const rows: number[] = [];
    const pixels: Uint8Array[] = [];
    maps.forEach((m: image.PixelMap, name: string) => {
      const buffer = new ArrayBuffer(m.getPixelBytesNumber());
      m.readPixelsToBufferSync(buffer);
      const size = m.getImageInfoSync().size;
      names.push(name);
      widths.push(size.width);
      heights.push(size.height);
      rows.push(m.getBytesNumberPerRow());
      pixels.push(new Uint8Array(buffer));
    });
    pet.hit(names, widths, heights, rows, pixels);
    this.painted = drawnPart((x: number, y: number) => pet.drawn(x, y), pet.size(), hitCell(PANEL_ROOM.density));
  }

  // of its box, each side 0 to 1: left, top, right, bottom
  private painted: number[] = [0, 0, 1, 1];

  /** Over the keys' board, shown (not under a panel, the keyboard up). */
  show(visible: boolean): void {
    if (visible !== this.visible) {
      this.visible = visible;
      if (!visible) {
        this.cancel();
      }
      this.showNow();
    }
  }

  private showNow(): void {
    const pet = this.pet;
    this.on = pet !== undefined && this.visible;
    if (pet !== undefined) {
      pet.show(this.on && this.motion, nowMs());
      this.tick();
    }
    this.region();
  }

  /** The panel's size, px; [screenTop] reads its top on the screen. */
  sized(wide: number, high: number, screenTop: () => number): void {
    this.screenTop = screenTop;
    if (wide !== this.wide || high !== this.high) {
      this.wide = wide;
      this.high = high;
      // a turn resizes it before the theme is drawn again: the spot read now is the new orientation's, and the cursor
      // last told is where the text was before the turn
      const screen = display.getDefaultDisplaySync();
      const landscape = screen.width > screen.height;
      if (landscape !== this.landscape) {
        this.landscape = landscape;
        this.cursor = undefined;
      }
      this.place();
    }
  }

  /** Shown: the panel may stand elsewhere on the screen than when it was laid out. */
  onScreen(): void {
    if (this.pet !== undefined && this.wide > 0) {
      this.told();
      this.fade();
    }
  }

  /** The toolbar's middle, px over the bar's: a pet at its end goes with it. */
  lift: number = 0;

  /** Placed anew from the panel's room. */
  place(): void {
    const pet = this.pet;
    const r: PanelRoom = PANEL_ROOM;
    if (pet === undefined || this.wide <= 0) {
      return;
    }
    const kl = r.left + r.side;
    const kr = this.wide - r.right - r.side;
    const barTop = r.above;
    const barBottom = barTop + r.bar;
    const bottom = this.high - r.bottom - r.below;
    if (!pet.above()) {
      const keys: PetBox = { left: kl, top: barBottom, right: kr, bottom: bottom };
      const words: PetBox = { left: kl, top: barTop - this.lift, right: kr - this.endSlot() - this.barRoom, bottom: barBottom - this.lift };
      this.reachEnd = this.barRoom > 0 ? this.endSlot() + this.barRoom : 0;
      const at = pet.overKeys(keys, words, true);
      this.left = at[0];
      this.top = at[1];
      this.scale = 1;
      this.region();
      this.told();
      return;
    }
    const end = this.endSlot();
    const stand = pet.stand({ left: kl, top: barTop - r.code, right: kr, bottom: bottom }, 0, true, this.spot(),
      { left: kl, top: barTop - this.lift, right: kr, bottom: barBottom - this.lift }, end);
    this.left = stand.left;
    this.top = stand.top;
    this.scale = stand.scale;
    const reach = stand.room > 0 ? end + stand.room : 0;
    this.reachStart = stand.roomStart ? reach : 0;
    this.reachEnd = stand.roomStart ? 0 : reach;
    this.fade();
    // its touches are taken where it stands now, also where the fade did not change
    this.region();
    this.said = this.saidNow();
    this.told();
  }

  // ⌄'s slot at the bar's end, px
  private endSlot(): number {
    return CANDIDATES.row?.button ?? PANEL_ROOM.bar;
  }

  // where it is drawn on the screen, for the log (uat reads it: hidden from a screen reader, it is in no layout dump)
  private told(): void {
    const top = this.screenTop();
    const side = Math.round(this.size * (this.lifted ? 1 : this.scale));
    // and the keyboard's top edge, the bar's top
    hilog.info(DOMAIN, TAG, 'pet box: %{public}d,%{public}d,%{public}d,%{public}d,%{public}d', Math.round(this.left),
      Math.round(this.top + top), Math.round(this.left) + side, Math.round(this.top + top) + side, Math.round(PANEL_ROOM.above + top));
  }

  private spot(): PetSpot | undefined {
    this.spots = Typing.settingsNow().fx.petSpots;
    return petSpotIn(this.spots, this.landscape, STYLE.floating) ?? undefined;
  }

  // as 选键盘's picks, so a backup carries it as Android's pet_spots
  private save(spot: PetSpot | undefined): void {
    // the app's page may have changed the other shapes' since it was placed
    this.spots = petSpotSet(Typing.settingsNow().fx.petSpots, this.landscape, STYLE.floating, spot);
    Typing.pickKeyboard([[PET_SPOTS, this.spots]], '没能记下宠物的位置');
    this.place();
  }

  /** Its canvas ready: the frame drawn before it was is drawn again. */
  redraw(): void {
    this.tick();
  }

  private tick(): void {
    clearTimeout(this.frameTimer);
    const pet = this.pet;
    if (pet === undefined || !this.on) {
      return;
    }
    const now = nowMs();
    this.draw(now);
    const next = pet.nextAt(now);
    if (next >= 0) {
      this.frameTimer = setTimeout(() => this.tick(), Math.max(0, next - now));
    }
  }

  private draw(now: number): void {
    const pet = this.pet;
    const c = this.ctx;
    const d = pet?.frame(now);
    c.clearRect(0, 0, this.size, this.size);
    const sheet = d === undefined || d === null ? undefined : this.sheets.get(d.name);
    if (d === undefined || d === null || sheet === undefined) {
      return;
    }
    if (this.lifted) {
      const inset = this.size * SHADOW_INSET;
      const h = this.size * SHADOW_HEIGHT;
      c.fillStyle = SHADOW;
      c.beginPath();
      c.ellipse(this.size / 2, this.size - h / 2, this.size / 2 - inset, h / 2, 0, 0, 2 * Math.PI);
      c.fill();
    }
    c.imageSmoothingEnabled = d.smooth;
    c.drawImage(sheet, d.sx, d.sy, d.sw, d.sh, d.dx, d.dy, d.dw, d.dh);
  }

  /** A key sent [send]. */
  key(send: string): void {
    const pet = this.pet;
    if (pet !== undefined && this.on) {
      if (pet.key(send, nowMs())) {
        this.tapNow();
      }
      this.tick();
    }
  }

  /** A touch on the keys or the bar, which its own view never sees: counted as Android's input view counts every finger. */
  keysTouched(e: TouchEvent): void {
    const pet = this.pet;
    const edge = e.type === TouchType.Down ? 'down' : e.type === TouchType.Up ? 'up' : e.type === TouchType.Cancel ? 'cancel' : '';
    if (pet === undefined || edge.length === 0) {
      return;
    }
    const now = nowMs();
    let tapNow = false;
    for (let i = Math.max(1, e.changedTouches.length); i > 0; i--) {
      tapNow = pet.keysTouched(edge, now) || tapNow;
    }
    if (tapNow && this.on) {
      this.tapNow();
    }
  }

  /** The text's cursor on the screen, px: x, its top and its height. */
  cursorAt(x: number, y: number, height: number): void {
    this.cursor = [x, y, y + height];
    this.fade();
  }

  // standing over the cursor, faded so what is typed shows through, and touches go to the app
  private fade(): void {
    const pet = this.pet;
    const c = this.cursor;
    // the screen asked only with a pet to fade: the cursor moves at nearly every key
    const top = pet === undefined || c === undefined ? 0 : this.screenTop();
    const on = pet !== undefined && c !== undefined && pet.faded(c[0], c[1] - top, c[2] - top);
    if (on !== this.faded && !(on && this.lifted)) {
      this.faded = on;
      // uat reads it
      hilog.info(DOMAIN, TAG, 'pet faded: %{public}s', String(on));
      if (on) {
        this.cancel();
      }
      this.region();
    }
  }

  private writes(): boolean {
    return Typing.shown.handwriting && Typing.shown.handwritingHere;
  }

  private actions(): string {
    return this.fx.petActions;
  }

  private region(): void {
    const pet = this.pet;
    this.takes = pet !== undefined && this.on && pet.takes(this.faded, this.writes(), this.actions());
    const box = pet === undefined || !this.on || !this.takes ? undefined : pet.boxAbove() ?? undefined;
    const rect: window.Rect | undefined = box === undefined ? undefined :
      drawnRegion(this.painted, box.left, box.top, box.right - box.left, box.bottom - box.top);
    PANEL_ROOM.petTakes(rect);
    this.offers = this.takes ? this.offered() : [];
  }

  private offered(): SpokenAction[] {
    const commands = petActionsRead(this.actions()).commands;
    const out: SpokenAction[] = [];
    GESTURES.forEach((g: string[], i: number) => {
      const command = commands[i] ?? '';
      if (command.length > 0) {
        out.push({ words: `${g[1]}：${commandName(command)}`, run: () => this.perform(g[0]) });
      }
    });
    if (this.pet?.above() === true) {
      MOVES.forEach((m: string[]) => out.push({ words: m[1], run: () => this.nudge(m[0]) }));
      out.push({ words: MOVE_BACK, run: () => this.nudge('') });
    }
    return out;
  }

  /** A screen reader's move: a tenth of the way [step], or back where the theme puts it (''), and where it is now said. */
  nudge(step: string): void {
    const pet = this.pet;
    const from = pet?.spotNow(this.spot());
    if (pet === undefined || from === undefined || from === null) {
      return;
    }
    const to = step === '' ? undefined : pet.nudged(from, step) ?? undefined;
    if (step !== '' && to === undefined) {
      this.said = `已到边上：${placeSaid(from)}`;
    } else {
      this.save(to);
    }
    TouchGuide.announce(this.said);
  }

  /** Whether a touch at [x], [y] of its box (vp) is its own. */
  hits(x: number, y: number): boolean {
    const pet = this.pet;
    const px = PANEL_ROOM.density / this.scale;
    return pet !== undefined && this.on && pet.takes(this.faded, this.writes(), this.actions()) && pet.drawn(x * px, y * px);
  }

  /** A touch on it: [wx], [wy] in the panel, [bx], [by] in its box, vp. */
  touch(type: TouchType, wx: number, wy: number, bx: number, by: number, fingers: number): void {
    const pet = this.pet;
    if (pet === undefined) {
      return;
    }
    const d = PANEL_ROOM.density;
    const x = wx * d;
    const y = wy * d;
    const now = nowMs();
    this.touchedAt = now;
    if (type === TouchType.Down) {
      if (fingers > 1) {
        this.cancel();
        return;
      }
      const took = pet.down(now, x, y, bx * d / this.scale, by * d / this.scale, true);
      if (took === 'count') {
        clearTimeout(this.holdTimer);
        this.holdTimer = setTimeout(() => this.held(now + SYSTEM_LONG_PRESS_MS), SYSTEM_LONG_PRESS_MS);
      }
    } else if (type === TouchType.Move) {
      const to = pet.moved(x, y);
      if (to !== null && to !== undefined) {
        this.left = to.left;
        this.top = to.top;
        if (to.tick) {
          this.buzz();
        }
      } else {
        this.waited();
      }
    } else if (type === TouchType.Up) {
      clearTimeout(this.holdTimer);
      if (!this.lifted) {
        pet.moved(x, y);
        this.waited();
      }
      const up = pet.up(now, x, y, this.double());
      if (up.act === 'double') {
        clearTimeout(this.waitTimer);
      }
      if (up.act === 'drop') {
        this.lifted = false;
        this.save(up.spot ?? undefined);
        this.tick();
      } else {
        this.act(up.act);
      }
    } else if (type === TouchType.Cancel) {
      this.cancel();
    }
  }

  private double(): boolean {
    return this.pet?.doubleSet(this.actions()) ?? false;
  }

  // [due]: a timer can run 1 ms before the wall clock says so, which asked once would miss the long press
  private held(due: number): void {
    const pet = this.pet;
    if (pet === undefined) {
      return;
    }
    const lifts = pet.held(Math.max(nowMs(), due));
    this.waited();
    if (lifts) {
      clearTimeout(this.waitTimer);
      this.buzz();
      this.lifted = true;
      this.tick();
    }
  }

  private buzz(): void {
    KeyFeedback.pet();
  }

  private act(act: string): void {
    if (act === 'tap' || act === 'double' || act === 'swipe') {
      this.perform(act);
    } else if (act === 'wait') {
      clearTimeout(this.waitTimer);
      const due = nowMs() + DOUBLE_TAP_MS;
      this.waitTimer = setTimeout(() => this.act(this.pet?.timeout(Math.max(nowMs(), due)) ?? 'none'), DOUBLE_TAP_MS);
    }
  }

  // a tap whose wait is over, once the touch after it is no second one: before what that touch does
  private waited(): void {
    this.act(this.pet?.timeout(nowMs()) ?? 'none');
  }

  // a key typed means no second tap is coming: the waiting one runs before it
  private tapNow(): void {
    clearTimeout(this.waitTimer);
    this.act(this.pet?.timeout(nowMs() + DOUBLE_TAP_MS) ?? 'none');
  }

  /** A gesture, a finger's or a screen reader's. */
  perform(gesture: string): void {
    const pet = this.pet;
    if (pet === undefined) {
      return;
    }
    const command = pet.perform(gesture, this.actions(), Typing.inPassword(), nowMs());
    // uat reads it
    hilog.info(DOMAIN, TAG, 'pet gesture: %{public}s,%{public}s', gesture, command ?? '');
    this.tick();
    if (command !== null && command !== undefined) {
      pet.running(true);
      try {
        this.run(command);
      } finally {
        pet.running(false);
      }
    }
  }

  /** A screen reader's tap on it: a click with no touch of its own before it. */
  clicked(): void {
    if (nowMs() - this.touchedAt > OWN_TOUCH_MS) {
      this.perform('tap');
    }
  }

  /** Nothing pending; a lifted pet put back where it stands. */
  cancel(): void {
    clearTimeout(this.holdTimer);
    clearTimeout(this.waitTimer);
    const pet = this.pet;
    if (pet !== undefined && pet.cancel(nowMs())) {
      this.lifted = false;
      this.place();
      this.tick();
    }
  }

  private saidNow(): string {
    const pet = this.pet;
    const spot = pet?.spotNow(petSpotIn(this.spots, this.landscape, STYLE.floating));
    return spot === undefined || spot === null ? '' : placeSaid(spot);
  }
}

export const PET: PetHost = new PetHost();

@ComponentV2
export struct PetLayer {
  // over the keys' board with the keyboard up
  @Param visible: boolean = false;
  // px, PetHost.lift
  @Param lift: number = 0;
  @Local pet: PetHost = PET;
  @Local room: PanelRoom = PANEL_ROOM;
  @Local style: KeyboardStyle = STYLE;
  private settling: number = -1;
  private highPx: number = 0;

  aboutToAppear(): void {
    this.pet.lift = this.lift;
    this.pet.show(this.visible);
  }

  @Monitor('visible')
  shownChanged(): void {
    if (this.visible) {
      this.pet.refresh();
    }
    this.pet.show(this.visible);
    clearTimeout(this.settling);
    if (this.visible) {
      // the system places the panel after it is shown: where it stands is read once it has
      this.settling = setTimeout(() => this.pet.onScreen(), SETTLE_MS);
    }
  }

  private topOnScreen(): number {
    // docked, the panel stands on the screen's bottom: the layer's offset read while a turn moves the panel is stale
    if (!STYLE.floating && this.highPx > 0) {
      return display.getDefaultDisplaySync().height - this.highPx;
    }
    try {
      return Math.round(this.getUIContext().getComponentUtils().getRectangleById('pet-layer').screenOffset.y);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'pet layer: %{public}s', (e as Error).message);
      return 0;
    }
  }

  @Monitor('lift')
  lifted(): void {
    this.pet.lift = this.lift;
    this.pet.place();
  }

  // docked and floating each keep a place of their own, though the panel may stay the same size
  @Monitor('style.floating')
  floated(): void {
    this.pet.place();
  }

  @Monitor('room.bar', 'room.density')
  barChanged(): void {
    this.pet.refresh();
  }

  @Monitor('room.above', 'room.side', 'room.left', 'room.right', 'room.bottom', 'room.below', 'room.code')
  roomChanged(): void {
    this.pet.place();
  }

  build() {
    Stack({ alignContent: Alignment.TopStart }) {
      this.drawn()
    }
    .width('100%')
    .height('100%')
    .hitTestBehavior(HitTestMode.Transparent)
    .id('pet-layer')
    .onAreaChange((_old: Area, now: Area) => {
      const ui = this.getUIContext();
      this.highPx = Math.round(ui.vp2px(now.height as number));
      this.pet.sized(Math.round(ui.vp2px(now.width as number)), this.highPx, () => this.topOnScreen());
    })
  }

  @Builder
  drawn() {
    if (this.pet.on) {
      Canvas(this.pet.ctx)
        .width(`${this.pet.size}px`)
        .height(`${this.pet.size}px`)
        .position({ x: `${this.pet.left}px`, y: `${this.pet.top}px` })
        .scale(this.pet.lifted ? { x: LIFT_SCALE, y: LIFT_SCALE, centerX: '50%', centerY: '100%' } :
          { x: this.pet.scale, y: this.pet.scale, centerX: 0, centerY: 0 })
        .translate({ y: this.pet.lifted ? -LIFT_VP : 0 })
        .opacity(this.pet.faded ? FADED : 1)
        .animation({ duration: Typing.settingsNow().fx.lasts(FADE_MS) })
        .hitTestBehavior(this.pet.takes ? HitTestMode.Default : HitTestMode.None)
        .onTouchIntercept((e: TouchEvent) => {
          const t = e.touches.length > 0 ? e.touches[0] : undefined;
          return t !== undefined && this.pet.hits(t.x, t.y) ? HitTestMode.Default : HitTestMode.None;
        })
        .onTouch((e: TouchEvent) => {
          const t = e.changedTouches.length > 0 ? e.changedTouches[0] : e.touches[0];
          this.pet.touch(e.type, t.windowX, t.windowY, t.x, t.y, e.touches.length);
          e.stopPropagation();
        })
        .accessibilityLevel(this.pet.takes ? 'yes' : 'no-hide-descendants')
        .accessibilityText('宠物')
        .accessibilityDescription(this.pet.said)
        .attributeModifier(new PetActions(this.pet.offers))
        .onClick(() => this.pet.clicked())
        .id('pet')
        .onReady(() => this.pet.redraw())
    }
  }
}
