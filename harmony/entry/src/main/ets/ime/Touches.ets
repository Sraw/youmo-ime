// A canvas's keys under its fingers: ArkUI's touch events handed to the Rust rules, what those answer done, their timer.
import { systemDateTime } from '@kit.BasicServicesKit';
import type { SwipeAction, TouchAct, TouchActs, TouchKey, TouchLive, TouchPoint, TouchRules } from 'libyoumo_ohos.so';

/** The timers a touch's holds and the offers run on: the system's, or a test's. */
export interface Timers {
  later(f: () => void, ms: number): number;
  stop(id: number): void;
}

export class SystemTimers implements Timers {
  later(f: () => void, ms: number): number {
    return setTimeout(f, ms);
  }

  stop(id: number): void {
    clearTimeout(id);
  }
}

/** Timers with their clock: what the keyboard's timing reads, the system's or a test's virtual one. */
export interface KeyClock extends Timers {
  /** ms since boot, the same clock touches are timed by. */
  now(): number;
}

export class SystemClock extends SystemTimers implements KeyClock {
  now(): number {
    return systemDateTime.getUptime(systemDateTime.TimeType.STARTUP, true) / 1e6;
  }
}

/** The one clock the keyboard's timing goes by: a harness puts its own in before the keyboard is made. */
export class Clock {
  static current: KeyClock = new SystemClock();

  static now(): number {
    return Clock.current.now();
  }

  static later(f: () => void, ms: number): number {
    return Clock.current.later(f, ms);
  }

  static stop(id: number): void {
    Clock.current.stop(id);
  }
}

export interface TouchDoors<K> {
  live: () => TouchLive;
  act: (key: K, act: TouchAct) => void;
  /** No key's: a glide's or handwriting's. */
  board: (act: TouchAct) => void;
  /** Names the field typed in. */
  field: () => string;
  failed: (e: Object) => void;
  /** After a call's acts: what they changed is drawn. */
  done: () => void;
}

export class KeyFingers<K> {
  private readonly touches: TouchRules;
  private readonly timers: Timers;
  private readonly doors: TouchDoors<K>;
  // a key redrawn as another stays the finger's that is on it
  private readonly keysOf: Map<number, K> = new Map();
  private readonly held: Set<number> = new Set();
  private timer: number = -1;
  private wakes: number = -1;
  private now: number = 0;
  // the last finger came down in it
  private field: string = '';

  constructor(touches: TouchRules, timers: Timers, doors: TouchDoors<K>) {
    this.touches = touches;
    this.timers = timers;
    this.doors = doors;
  }

  keys(keys: K[], specs: TouchKey[]): void {
    if (this.held.size === 0) {
      this.keysOf.clear();
    }
    this.touches.keys(specs).forEach((n: number, i: number) => this.keysOf.set(n, keys[i]));
  }

  /** all: every finger down. */
  down(f: TouchPoint, time: number, all: number[]): void {
    const field = this.doors.field();
    // what the last field's touch still held (a key, a stroke after its lift) is acted on in none
    if (field !== this.field && this.wakes >= 0) {
      this.cancel();
    }
    // one not among them lifted unseen
    this.held.clear();
    all.forEach((id: number) => this.held.add(id));
    this.held.add(f.id);
    this.field = field;
    this.told((live: TouchLive) => this.touches.down(f.id, f.x, f.y, time, all.includes(f.id) ? all : all.concat([f.id]), live));
  }

  /** past: the places since the last event, the older first. */
  moved(fingers: TouchPoint[], past: TouchPoint[], time: number): void {
    this.told((live: TouchLive) => this.touches.moved(fingers, past, time, live));
  }

  up(f: TouchPoint, time: number): void {
    this.held.delete(f.id);
    this.told((live: TouchLive) => this.touches.up(f.id, f.x, f.y, time, live));
  }

  /** Every finger let go, nothing typed. */
  cancel(): void {
    this.held.clear();
    this.told((live: TouchLive) => this.touches.cancel(live), true);
  }

  /** The window folded, unfolded or turned under the fingers: each let go as cancel lets go, the code kept. */
  resized(): void {
    this.held.clear();
    this.told((live: TouchLive) => this.touches.resized(live), true);
  }

  /** A screen reader's actions on [key]: each way whose swipe runs something now. */
  actions(key: K): SwipeAction[] {
    const n = this.numberOf(key);
    try {
      return n === undefined ? [] : this.touches.actions(n, this.doors.live());
    } catch (e) {
      this.doors.failed(e);
      return [];
    }
  }

  /** One of [actions] picked: done as the swipe's lift would. */
  runAction(key: K, way: number): void {
    const n = this.numberOf(key);
    if (n !== undefined) {
      this.told((live: TouchLive) => this.touches.runAction(n, way, live));
    }
  }

  private numberOf(key: K): number | undefined {
    let found: number | undefined = undefined;
    this.keysOf.forEach((k: K, n: number) => {
      if (k === key) {
        found = n;
      }
    });
    return found;
  }

  // nothing thrown leaves here: it would end the keyboard
  private told(call: (live: TouchLive) => TouchActs, cancels: boolean = false): void {
    try {
      const live = this.doors.live();
      this.now = live.now;
      this.act(call(live));
    } catch (e) {
      this.doors.failed(e);
      if (!cancels) {
        this.cancel();
      }
    }
  }

  private act(a: TouchActs): void {
    // set first: an act may let every finger go, whose timer is then the last told
    this.wakeAt(a.wakeAt);
    a.acts.forEach((act: TouchAct) => {
      const key = this.keysOf.get(act.key);
      if (key !== undefined) {
        this.doors.act(key, act);
      } else if (act.key === 0) {
        this.doors.board(act);
      }
    });
    if (a.acts.length > 0) {
      this.doors.done();
    }
  }

  private wakeAt(at: number): void {
    if (at === this.wakes) {
      return;
    }
    this.wakes = at;
    if (this.timer !== -1) {
      this.timers.stop(this.timer);
      this.timer = -1;
    }
    if (at >= 0) {
      this.timer = this.timers.later(() => {
        this.timer = -1;
        this.wakes = -1;
        // the canvas may be gone or the field another by now, the lift never seen: a held ⌫ deletes nothing there
        if (this.doors.field() !== this.field) {
          this.cancel();
        } else {
          this.told((live: TouchLive) => this.touches.wake(live));
        }
      }, Math.max(0, at - this.now));
    }
  }
}
