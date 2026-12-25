// Handwriting on the keys: the Rust pad, its reads and the keys typed beside them (libyoumo_ohos.so's Handwriting), with
// their timers, held keys and the ink's fading, as Android's KeyInk.
import { hilog } from '@kit.PerformanceAnalysisKit';
import type { Engine, Handwriting, InkTurn, KeyReply } from 'libyoumo_ohos.so';
import type { Timers } from './Touches';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// KeyInk.FADE_MILLIS
const FADE_MS = 150;
const FRAME_MS = 16;
const KEYS = 0x7fffffff;
// a timer this late: the thread was held up, and a stroke begun in time may be in line behind it, for two frames at most
const LATE_MS = 50;
const BEHIND_MS = 32;

export interface InkDoors {
  /** The one written to; undefined for none. */
  engine: () => Engine | undefined;
  now: () => number;
  pauseMs: () => number;
  /** The reading its turn came for: delivered, and the reply applied as a key's. */
  deliver: () => void;
  unloadable: () => void;
}

class HeldKey {
  readonly action: string;
  readonly run: () => void;

  constructor(action: string, run: () => void) {
    this.action = action;
    this.run = run;
  }
}

export class Ink {
  readonly pad: Handwriting;
  /** The ink changed: the keyboard shown draws it. */
  drawn: () => void = () => {};
  private readonly timers: Timers;
  private readonly doors: InkDoors;
  private readonly held: Map<number, HeldKey> = new Map();
  private pressed: number = 0;
  private lifted: number = 0;
  private turning: boolean = false;
  private timer: number = -1;
  private fadeTimer: number = -1;
  private fading: number[][] = [];
  private fadeFrom: number = 0;
  // nothing is asked of the pad at a key of one who never writes
  private wrote: boolean = false;
  // the pad's, asked for again only where more than the pen's points changed
  private inked: number[][] | undefined = undefined;

  constructor(made: (notice: () => void) => Handwriting, timers: Timers, doors: InkDoors) {
    this.pad = made(() => this.turns());
    this.timers = timers;
    this.doors = doors;
  }

  /** [ago]: ms since the finger came down. */
  down(x: number, y: number, ago: number = 0): void {
    this.wrote = true;
    const ends = this.pad.wakeAt();
    if (ends >= 0 && this.doors.now() - ago >= ends) {
      this.tick();
    }
    this.pad.setPause(this.doors.pauseMs());
    this.pad.down(this.doors.engine() ?? null, x, y);
    this.wake();
  }

  moved(points: number[]): void {
    this.pad.moved(points);
    this.inked?.[this.inked.length - 1]?.push(...points);
  }

  up(): void {
    this.lifted = this.doors.now();
    this.pad.up(this.lifted);
    this.turns();
  }

  cancel(): void {
    this.pad.cancel(this.doors.now());
    this.wake();
  }

  /** ⌫ would take a stroke back. */
  written(): boolean {
    return this.wrote && this.pad.written();
  }

  /** Something is being written or read. */
  busy(): boolean {
    return this.wrote && this.pad.busy();
  }

  /** The models let go of till the next stroke or 手写 turned on. */
  rest(engine: Engine): void {
    if (!this.pad.busy()) {
      this.pad.engine(null);
      this.pad.engine(engine);
    }
  }

  /** A key of the keyboard's in its turn among what is being read; action as Handwriting.took's. */
  key(action: string, run: () => void): void {
    if (!this.wrote) {
      run();
      return;
    }
    this.pressed = this.pressed % KEYS + 1;
    if (this.pad.press(this.doors.engine() ?? null, this.pressed)) {
      this.run(action, run);
    } else {
      this.held.set(this.pressed, new HeldKey(action, run));
    }
    this.turns();
  }

  /** After every answer of the engine's. */
  followed(): void {
    const engine = this.doors.engine();
    if (!this.wrote || engine === undefined) {
      return;
    }
    const done = this.pad.followed(engine);
    if (done !== null) {
      this.fade(done);
    }
    this.wake();
  }

  /** The keys under it went: what it read stays typed. */
  wipe(): void {
    if (this.wrote) {
      this.pad.wipe();
      this.fading = [];
      this.wake();
      this.drawn();
    }
  }

  /** Another field, or the keyboard hidden: nothing read or pressed before comes after it. */
  restart(): void {
    this.held.clear();
    if (this.wrote) {
      this.pad.restart();
      this.fading = [];
      this.wake();
      this.drawn();
    }
  }

  /** The same field's input restarting, before the engine's ends: the ink stays, as another piece. */
  goOn(engine: Engine, learning: boolean): KeyReply | null {
    return this.wrote ? this.pad.goOn(engine, learning) : null;
  }

  /** What goOn took back told the engine again. */
  toldAgain(engine: Engine, learning: boolean): KeyReply | null {
    return this.wrote ? this.pad.toldAgain(engine, learning) : null;
  }

  /** Those done, with their alpha, then all still written. */
  shown(each: (strokes: number[][], alpha: number) => void): void {
    const t = this.doors.now() - this.fadeFrom;
    if (this.fading.length > 0 && t < FADE_MS) {
      each(this.fading, (FADE_MS - t) / FADE_MS);
    }
    if (this.wrote) {
      this.inked ??= this.pad.strokes();
      each(this.inked, 1);
    }
  }

  close(): void {
    this.held.clear();
    this.timers.stop(this.timer);
    this.timers.stop(this.fadeTimer);
    this.drawn = () => {};
    this.pad.close();
  }

  private run(action: string, run: () => void): void {
    if (this.pad.took(this.doors.engine() ?? null, action, this.doors.now())) {
      this.inked = undefined;
      this.drawn();
    } else {
      run();
    }
  }

  private turns(): void {
    if (this.turning) {
      return;
    }
    this.turning = true;
    try {
      for (let t = this.pad.turn(); t !== null; t = this.pad.turn()) {
        try {
          this.step(t);
        } catch (e) {
          hilog.error(DOMAIN, TAG, 'handwriting: %{private}s', (e as Error).message);
        }
      }
    } finally {
      this.turning = false;
      this.wake();
    }
  }

  private step(t: InkTurn): void {
    if (t.kind === 'reading') {
      this.doors.deliver();
      hilog.debug(DOMAIN, TAG, 'handwriting: candidates %{public}d ms after the stroke', this.doors.now() - this.lifted);
    } else if (t.kind === 'unloadable') {
      this.doors.unloadable();
    } else {
      const key = this.held.get(t.key);
      // those before it never come
      for (const id of Array.from(this.held.keys())) {
        this.held.delete(id);
        if (id === t.key) {
          break;
        }
      }
      if (key !== undefined) {
        this.run(key.action, key.run);
      }
    }
  }

  private fade(strokes: number[][]): void {
    this.fading = strokes;
    this.fadeFrom = this.doors.now();
    this.frame();
  }

  private frame(): void {
    this.timers.stop(this.fadeTimer);
    if (this.doors.now() - this.fadeFrom < FADE_MS) {
      this.fadeTimer = this.timers.later(() => this.frame(), FRAME_MS);
    } else {
      this.fading = [];
    }
    this.drawn();
  }

  // after all that may change the pad
  private wake(): void {
    this.inked = undefined;
    this.timers.stop(this.timer);
    const at = this.pad.wakeAt();
    if (at >= 0) {
      this.timer = this.timers.later(() => {
        if (this.doors.now() - at > LATE_MS) {
          this.timer = this.timers.later(() => this.tick(), BEHIND_MS);
        } else {
          this.tick();
        }
      }, Math.max(0, at - this.doors.now()));
    }
  }

  private tick(): void {
    const done = this.pad.tick(this.doors.now());
    this.wake();
    if (done !== null) {
      this.fade(done);
    }
  }
}
