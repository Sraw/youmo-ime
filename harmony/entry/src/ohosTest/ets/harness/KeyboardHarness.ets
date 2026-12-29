// The keyboard's keys with no page: KeyboardActs builds the board's scene from the HAP's own layouts and theme, and a
// tap goes in as a finger at a key's centre, through the same Rust touch rules, on the virtual clock.
import { abilityDelegatorRegistry } from '@kit.TestKit';
import { common } from '@kit.AbilityKit';
import { UIUtils } from '@kit.ArkUI';
import { fileIo } from '@kit.CoreFileKit';
import { preferences } from '@kit.ArkData';
import { SceneSize, SceneTheme, TouchAct, TouchPoint } from 'libyoumo_ohos.so';
import { ActsView, DrawnPop, KeyboardActs, textOf } from '../../../main/ets/ime/KeyboardActs';
import { Box, KeyNode, Lacking, Scene } from '../../../main/ets/ime/scene/SceneBytes';
import { FAMILY, measured } from '../../../main/ets/ime/scene/ScenePainter';
import { Clock } from '../../../main/ets/ime/Touches';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { Typing } from '../../../main/ets/ime/Typing';
import { codeLine } from '../../../main/ets/ime/OverApp';
import { MOVING } from '../../../main/ets/ime/MovingPicture';
import { FakeField } from './FakeField';
import { MemoryPrefs } from './MemoryPrefs';
import { FIELD_START } from './ClientCases';
import { SettingsStore, Writer } from '../../../main/ets/common/Settings';
import { SeenFiles, SystemData } from '../../../main/ets/common/SettingsFiles';
import { PAGE_DENSITY, PAGE_HEIGHT, PAGE_WIDTH } from './PageKeys';
import { afterCase, need, present } from './Strict';
import { PACK_NAME } from '../../../main/ets/common/Packs';
import { VirtualClock } from './VirtualClock';

// the HAP's built-in theme, as Typing.drawnTheme starts
const THEME = 'scene/pixel.xml';
const MEASURE_PX = 512;
// the engine opening, in real time: it reads the text pack
const OPEN_MS = 20000;
const REAL_STEP_MS = 50;

// the keys whose page's monitors the harness's stand in for
let following: KeyboardActs | undefined = undefined;

function followFieldStart(): void {
  following?.fieldStarted();
  following?.rebuild();
}

function followOpens(): void {
  following?.engineOpened();
}

function followShape(): void {
  following?.shapeChanged();
}

function followPreedit(): void {
  following?.preeditChanged();
}

function followCaps(): void {
  following?.capsTold();
}

function followMethod(): void {
  following?.methodChanged();
}

function followLetters(): void {
  if (following?.board === 'Text') {
    following.lettersChanged();
  }
}

function followLayouts(): void {
  following?.layoutsChanged();
}

function followStop(): void {
  following?.fieldStopped();
}

function followQuick(): void {
  following?.quickChanged();
}

// each of Typing.shown's fields KeyboardPage's @Monitors follow, with what its monitor does
const FOLLOWS: Map<string, () => void> = new Map<string, () => void>([
  ['fieldStarts', followFieldStart], ['preedit', followPreedit], ['capsTold', followCaps], ['im', followMethod],
  ['letters', followLetters], ['scheme', followLetters], ['opens', followOpens], ['flips', followOpens],
  ['writing', followShape], ['plain', followShape], ['tables', followShape], ['layouts', followLayouts],
  ['fieldStops', followStop], ['hides', followStop], ['quick', followQuick]]);
const FOLLOWED: string[] = Array.from(FOLLOWS.keys());

class Change {
  readonly before: Object | undefined;
  now: Object | undefined;

  constructor(before: Object | undefined, now: Object | undefined) {
    this.before = before;
    this.now = now;
  }
}

// what the fields went from and to since the monitors last ran. The page's are V2's, which run once the code that
// changed a field has ended (a key's whole press, its typed() too), once for a task's changes, and not at all for one
// back as it was; this harness's are told at once and keep it for heardRun.
let heard: Map<string, Change> = new Map();

function hear(m: IMonitor): void {
  m.dirty.forEach((path: string) => {
    const v = m.value<Object>(path);
    heard.set(path, new Change(heard.has(path) ? heard.get(path)?.before : v?.before, v?.now));
  });
}

// the monitors as the page's run between tasks: those whose fields moved, once each, in the order heard; what they move
// runs next
function heardRun(): void {
  while (heard.size > 0) {
    const changed = heard;
    heard = new Map();
    const run: Array<() => void> = [];
    changed.forEach((c: Change, path: string) => {
      const f = FOLLOWS.get(path);
      if (f !== undefined && c.before !== c.now && !run.includes(f)) {
        run.push(f);
      }
    });
    run.forEach((f: () => void) => f());
  }
}

export function realWait(ms: number): Promise<void> {
  return new Promise<void>((done: () => void) => {
    setTimeout(done, ms);
  });
}

/** What the page would draw, kept to be read. */
class PageRecord implements ActsView {
  builds: number = 0;
  picker: string[] = [];
  readonly acts: string[] = [];
  private readonly ctx: OffscreenCanvasRenderingContext2D =
    new OffscreenCanvasRenderingContext2D(MEASURE_PX, MEASURE_PX, new RenderingContextSettings(true));

  built: (scene: Scene) => void = () => {
    this.builds++;
  };
  // each draw asked for besides a build's: its place, none for the whole
  readonly draws: (Box | undefined)[] = [];
  draw: (around?: Box) => void = (around?: Box) => {
    this.draws.push(around);
  };
  bare: () => boolean = () => true;
  pops: DrawnPop[] = [];
  drawPops: (pops: DrawnPop[]) => void = (pops: DrawnPop[]) => {
    this.pops = pops;
  };
  clearPop: () => void = () => {
    this.pops = [];
  };
  trail: (line: number[]) => void = () => {};
  pickerAdds: boolean = false;
  pick: (rows: string[], adds: boolean) => void = (rows: string[], adds: boolean) => {
    this.picker = rows;
    this.pickerAdds = adds;
  };
  openSymbols: () => void = () => {};
  barHeight: () => number = () => 0;
  measure: (t: Lacking) => SceneSize = (t: Lacking) => measured(this.ctx, t, FAMILY);
  image: (file: string) => undefined = () => undefined;
  heard: (key: KeyNode, act: TouchAct) => void = (key: KeyNode, act: TouchAct) => {
    this.acts.push(`${act.kind} ${key.id}`);
  };
}

// the app's own pack is installed: the HSP beside the HAPs
function ownPack(context: common.Context): boolean {
  try {
    return context.createModuleContext('textpack').resourceManager.getRawFileListSync('').includes(PACK_NAME);
  } catch (e) {
    return false;
  }
}

// the case's directory for the data group's, which the test process has none of
const LATE_MS = 50;

class CaseData extends SystemData {
  // found a moment after it is asked for, as the system answers of a data group
  late: boolean = false;

  find(_grouped: boolean | undefined): Promise<void> {
    return this.late ? realWait(LATE_MS).then(() => super.find(false)) : super.find(false);
  }
}

export class KeyboardHarness {
  readonly clock: VirtualClock = new VirtualClock();
  readonly view: PageRecord = new PageRecord();
  readonly acts: KeyboardActs;
  // finger ids, one per touch
  private finger: number = 0;
  private downs: number[] = [];
  private closed: boolean = false;

  // the clock goes in first: what the keyboard makes from here on times by it
  private constructor() {
    this.clock.install(heardRun);
    afterCase(() => this.close());
    this.acts = new KeyboardActs(this.view);
  }

  /** The keys at [width] by [height] px and [density] (vp2px(1)), built once. */
  static open(width: number, height: number, density: number): KeyboardHarness {
    const h = new KeyboardHarness();
    h.begin(width, height, density);
    return h;
  }

  private begin(width: number, height: number, density: number): void {
    const res = abilityDelegatorRegistry.getAbilityDelegator().getAppContext().resourceManager;
    this.acts.load(res);
    this.acts.start(density);
    this.acts.theme = new SceneTheme(textOf(res, THEME), false, {}, {}, undefined);
    this.acts.ready = true;
    this.resize(width, height);
  }

  /** The keys' canvas at another size and, as a fold may change it, [density], laid out as the page lays it out. */
  resize(width: number, height: number, density?: number): void {
    if (density !== undefined) {
      this.acts.densityIs(density);
    }
    this.acts.pxWidth = width;
    this.acts.pxHeight = height;
    this.acts.rebuild();
  }

  scene(): Scene {
    return present(this.acts.scene, 'scene');
  }

  key(id: string): KeyNode {
    return present(this.scene().keys.find((k: KeyNode) => k.id === id), `key ${id}`);
  }

  /** A finger down at the key's centre and up after [holdMs]: the key Rust's rules land it on must be [id]. */
  tap(id: string, holdMs: number = 40, across: number = 0.5): void {
    const b = this.key(id).hit.bounds;
    const x = b.left + (b.right - b.left) * across;
    const y = (b.top + b.bottom) / 2;
    const fingers = present(this.acts.fingers, 'fingers');
    const heard = this.view.acts.length;
    const f = ++this.finger;
    this.acts.beforeDown(0);
    fingers.down({ id: f, x: x, y: y }, Clock.now(), [f]);
    this.clock.advance(holdMs);
    fingers.up({ id: f, x: x, y: y }, Clock.now());
    const landed = this.view.acts.slice(heard).filter((a: string) => a.startsWith('pressed ')).map((a: string) => a.substring(8));
    if (landed.length === 0 || landed.some((k: string) => k !== id)) {
      throw new Error(`harness: a tap on ${id} landed on ${landed.join(',') || 'no key'}`);
    }
  }

  /** The keyboard with the real engine and the app's own text pack, typing into [field] once the engine is open; with
   *  [files], by name, in a data group's directory; [late], [field] starts before that directory is found. */
  static async typing(field: FakeField, settings: Map<string, preferences.ValueType> = new Map(),
    files?: Map<string, string>, late: boolean = false): Promise<KeyboardHarness> {
    const context = abilityDelegatorRegistry.getAbilityDelegator().getAppContext();
    need(ownPack(context), 'the text pack (build-hap.sh TEXT_PACK, its HSP installed)');
    // the event loop turns between cases: run on in one task, they are a main thread stuck, which the system kills
    await realWait(1);
    const h = new KeyboardHarness();
    // each case's own process, as it were: the last one's engine closed, its words and files gone
    await Typing.resetForTests();
    // closing the engine and opening the next in one task holds the main thread for both
    await realWait(1);
    const dir = `${context.filesDir}/harness`;
    if (fileIo.accessSync(dir)) {
      fileIo.rmdirSync(dir);
    }
    fileIo.mkdirSync(dir);
    Typing.setFiles(dir, context.resourceManager);
    files?.forEach((text: string, name: string) => {
      const f = fileIo.openSync(`${dir}/${name}`, fileIo.OpenMode.CREATE | fileIo.OpenMode.WRITE_ONLY);
      fileIo.writeSync(f.fd, text);
      fileIo.closeSync(f);
    });
    const own = new SystemData(context, dir);
    own.find(false);
    const prefs = new MemoryPrefs(files !== undefined);
    // as the app's uat build writes them (UatReset's `set`), before the keyboard reads any
    const data = new CaseData(context, dir);
    data.find(false);
    const app = new SettingsStore(prefs, Writer.APP, data, new SeenFiles(own));
    // uat.py's HarmonyOS baseline first (its one change to the defaults), then the case's own
    await app.put('english_auto_caps', false);
    for (const e of settings.entries()) {
      await app.put(e[0], e[1]);
    }
    const keyboards = new CaseData(context, dir);
    keyboards.late = late;
    Typing.useStore(context, new SettingsStore(prefs, Writer.KEYBOARD, keyboards, new SeenFiles(own)));
    h.app = app;
    h.begin(PAGE_WIDTH, PAGE_HEIGHT, PAGE_DENSITY);
    h.follow();
    h.switchField(field);
    await h.until(() => Typing.shown.opens > 0 && Typing.shown.gate === undefined, OPEN_MS);
    h.settle();
    return h;
  }

  field: FakeField | undefined = undefined;
  private app: SettingsStore | undefined = undefined;

  /** The app's own, as its pages hold it. */
  store(): SettingsStore {
    return present(this.app, 'the app');
  }

  /** A setting changed on the app's pages, which the keyboard reads at its next field. */
  put(key: string, value: preferences.ValueType): Promise<void> {
    return present(this.app, 'the app').put(key, value);
  }

  // KeyboardPage's monitors, which the keys follow: Typing tells its changes by the same fields
  private follow(): void {
    following = this.acts;
    heard = new Map();
    UIUtils.addMonitor(Typing.shown, FOLLOWED, hear, { isSynchronous: true });
  }

  /** Where the keyboard's own files are, 双拼's schemes among them. */
  engineDir(): string {
    return present(this.app?.foundPath('engine'), 'the engine directory');
  }

  clipboardDir(): string {
    return present(this.app?.foundPath('clipboard'), 'the clipboard directory');
  }

  /** [field] focused, as ClientCases measured IME Kit telling it. */
  switchField(field: FakeField, asks: boolean = true): void {
    this.field = field;
    FIELD_START.forEach((event: string) => {
      if (event === 'editorAttributeChanged') {
        ImeEvents.attributeChanged(field.getEditorAttributeSync());
      } else if (event === 'inputStart') {
        ImeEvents.inputStart(field);
      } else if (event === 'keyboardShow') {
        if (asks) {
          ImeEvents.keyboardShow();
        }
      } else {
        ImeEvents.selectionChanged(field.start, field.end);
      }
    });
    this.settle();
  }

  /**
   * The monitors run, then what the system tells back of the field's edits, each as a task of its own, until there is no
   * more; the timers due now run.
   */
  settle(): void {
    heardRun();
    const field = this.field;
    for (let told = field?.take() ?? []; told.length > 0; told = field?.take() ?? []) {
      told.forEach((at: number[]) => {
        ImeEvents.selectionChanged(at[0], at[1]);
        heardRun();
      });
    }
    this.clock.advance(0);
  }

  /** Waits for [ready], the virtual clock moved on with the real one, failing past [realMs]. */
  async until(ready: () => boolean, realMs: number): Promise<void> {
    for (let waited = 0; !ready(); waited += REAL_STEP_MS) {
      if (waited >= realMs) {
        throw new Error(`harness: not ready in ${realMs} ms`);
      }
      await realWait(REAL_STEP_MS);
      this.clock.advance(REAL_STEP_MS);
      this.settle();
    }
  }

  /** [realMs] of the real clock, for what is answered in a task of its own. */
  async wait(realMs: number): Promise<void> {
    await realWait(realMs);
    this.settle();
  }

  /**
   * A finger down on the key, moved [across] and [down] key widths (q to w) over 300 ms in 15 steps, as uat.py's
   * slide draws it, then lifted; what the field tells back, told.
   */
  swipe(id: string, across: number, down: number = 0, settled: boolean = true): void {
    const b = this.key(id).hit.bounds;
    const x = (b.left + b.right) / 2;
    const y = (b.top + b.bottom) / 2;
    const width = this.key('w').hit.bounds.left - this.key('q').hit.bounds.left;
    const fingers = present(this.acts.fingers, 'fingers');
    const f = ++this.finger;
    this.acts.beforeDown(0);
    fingers.down({ id: f, x: x, y: y }, Clock.now(), [f]);
    const steps = 15;
    for (let i = 1; i <= steps; i++) {
      this.clock.advance(300 / steps);
      fingers.moved([{ id: f, x: x + across * width * i / steps, y: y + down * width * i / steps }], [], Clock.now());
      this.settle();
    }
    fingers.up({ id: f, x: x + across * width, y: y + down * width }, Clock.now());
    // unsettled: what the field tells of it still on its way, as a key tapped at once meets it
    if (settled) {
      this.settle();
    }
  }

  /** A finger from the key's centre through each of [legs] (across, down: key widths from the centre), lifted at the last. */
  slide(id: string, legs: number[][]): void {
    const b = this.key(id).hit.bounds;
    const width = this.key('w').hit.bounds.left - this.key('q').hit.bounds.left;
    const fingers = present(this.acts.fingers, 'fingers');
    const f = ++this.finger;
    this.acts.beforeDown(0);
    let x = (b.left + b.right) / 2;
    let y = (b.top + b.bottom) / 2;
    const x0 = x;
    const y0 = y;
    fingers.down({ id: f, x: x, y: y }, Clock.now(), [f]);
    for (const leg of legs) {
      const from = [x, y];
      for (let i = 1; i <= 10; i++) {
        this.clock.advance(20);
        x = from[0] + (x0 + leg[0] * width - from[0]) * i / 10;
        y = from[1] + (y0 + leg[1] * width - from[1]) * i / 10;
        fingers.moved([{ id: f, x: x, y: y }], [], Clock.now());
        this.settle();
      }
    }
    fingers.up({ id: f, x: x, y: y }, Clock.now());
    this.settle();
  }

  /**
   * Fingers down on [a] then, 30 ms after, on [b], moved together by [across] and [down] key widths, then lifted in
   * turn: a two-finger swipe, or with both 0 two thumbs typing.
   */
  twoFingers(a: string, b: string, across: number, down: number): void {
    const centre = (id: string): number[] => {
      const r = this.key(id).hit.bounds;
      return [(r.left + r.right) / 2, (r.top + r.bottom) / 2];
    };
    const width = this.key('w').hit.bounds.left - this.key('q').hit.bounds.left;
    const fingers = present(this.acts.fingers, 'fingers');
    const at = [centre(a), centre(b)];
    const ids = [++this.finger, ++this.finger];
    const point = (n: number, k: number): TouchPoint => ({ id: ids[n], x: at[n][0] + across * width * k, y: at[n][1] + down * width * k });
    this.acts.beforeDown(0);
    fingers.down(point(0, 0), Clock.now(), [ids[0]]);
    this.clock.advance(30);
    this.acts.beforeDown(0);
    fingers.down(point(1, 0), Clock.now(), ids.slice());
    const steps = 10;
    for (let i = 1; i <= steps; i++) {
      this.clock.advance(16);
      fingers.moved([point(0, i / steps), point(1, i / steps)], [], Clock.now());
      this.settle();
    }
    this.clock.advance(16);
    fingers.up(point(0, 1), Clock.now());
    this.clock.advance(16);
    fingers.up(point(1, 1), Clock.now());
    this.settle();
  }

  /**
   * A finger put down at the key's centre and left there, among [lift]'s others still down. KeyboardPage.touched's
   * KEY_EFFECTS.touchedAt is left out, here and in tap: it moves only the effects drawn. Settled, as the device runs
   * the monitors before the next touch.
   */
  press(id: string): number {
    const b = this.key(id).hit.bounds;
    const f = ++this.finger;
    this.downs.push(f);
    this.acts.beforeDown(0);
    present(this.acts.fingers, 'fingers').down({ id: f, x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 }, Clock.now(),
      this.downs.slice());
    this.settle();
    return f;
  }

  /** [press]'s finger [f] on [id] lifted, what the field tells back, told. */
  lift(f: number, id: string): void {
    const b = this.key(id).hit.bounds;
    this.downs = this.downs.filter((d: number) => d !== f);
    present(this.acts.fingers, 'fingers').up({ id: f, x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 }, Clock.now());
    this.settle();
  }

  /**
   * The panel hidden, as YoumoIme's panel 'hide' tells it to the keys. VOICE.hidden and clipWatchHidden are left out: a
   * case hiding the panel while voice listens needs them.
   */
  hide(): void {
    Typing.shown.showing = false;
    Typing.shown.hides++;
    Typing.hidden();
    MOVING.hidden();
    this.settle();
  }

  /** The key held [ms] where it is, then lifted. */
  hold(id: string, ms: number): void {
    this.tap(id, ms);
    this.settle();
  }

  /** The code line over the bar, as uat.py's preedit() reads it: its cursor a |, empty where nothing is typed. */
  preedit(): string {
    return codeLine(Typing.shown);
  }

  /** Each letter's key tapped, the field's answers told after each. */
  type(letters: string): void {
    for (const c of letters) {
      this.tap(c);
      this.settle();
    }
  }

  /**
   * The field stopped, the monitors and the clock put back; again is nothing. A case's end closes it too. */
  close(): void {
    if (this.closed) {
      return;
    }
    this.closed = true;
    try {
      if (this.field !== undefined) {
        ImeEvents.inputStop();
      }
      this.acts.fingers?.cancel();
    } finally {
      if (following === this.acts) {
        UIUtils.clearMonitor(Typing.shown, FOLLOWED);
        following = undefined;
        heard = new Map();
      }
      this.clock.uninstall();
    }
  }
}
