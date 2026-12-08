// What the keys' canvas does with fingers and held keys, apart from the canvas so it is tested.

/**
 * The finger whose key is held, by its touch id. A second finger down lets the first one's key go as if lifted, so
 * two thumbs typing over each other type both keys in the order pressed; the first finger's later moves and lift are
 * then nobody's.
 */
export class Fingers {
  private held: number | undefined = undefined;

  /** A finger down: true if another finger still held a key, to be let go first. */
  down(id: number): boolean {
    const earlier = this.held !== undefined && this.held !== id;
    this.held = id;
    return earlier;
  }

  holds(id: number): boolean {
    return this.held === id;
  }

  /** A finger up: true if it held the key. */
  up(id: number): boolean {
    if (this.held !== id) {
      return false;
    }
    this.held = undefined;
    return true;
  }

  /** Every finger gone (a cancel, a field's end): true if one held a key. */
  cancel(): boolean {
    const was = this.held !== undefined;
    this.held = undefined;
    return was;
  }
}

/** The timers a repeat runs on: the system's, or a test's. */
export interface Timers {
  later(f: () => void, ms: number): number;
  every(f: () => void, ms: number): number;
  stop(id: number): void;
}

export class SystemTimers implements Timers {
  later(f: () => void, ms: number): number {
    return setTimeout(f, ms);
  }

  every(f: () => void, ms: number): number {
    return setInterval(f, ms);
  }

  stop(id: number): void {
    clearTimeout(id);
    clearInterval(id);
  }
}

/**
 * A held key acting again and again (Backspace), as Android's: once at the press, then after a pause every so often.
 * It stops by itself once `still` says the field it began in is gone, since the canvas that would see the lift may be
 * taken down (the expanded candidates closing) or the field may end under the finger.
 */
export class KeyRepeat {
  private readonly timers: Timers;
  private readonly after: number;
  private readonly every: number;
  private timer: number = -1;

  constructor(timers: Timers, after: number, every: number) {
    this.timers = timers;
    this.after = after;
    this.every = every;
  }

  start(act: () => void, still: () => boolean): void {
    this.stop();
    act();
    this.timer = this.timers.later(() => {
      this.timer = this.timers.every(() => {
        if (still()) {
          act();
        } else {
          this.stop();
        }
      }, this.every);
    }, this.after);
  }

  stop(): void {
    if (this.timer !== -1) {
      this.timers.stop(this.timer);
      this.timer = -1;
    }
  }

  running(): boolean {
    return this.timer !== -1;
  }
}
