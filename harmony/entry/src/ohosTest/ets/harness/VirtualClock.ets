// The keyboard's clock in a test: time moves only when the test says, its timers run in the order they fall due; Rust's
// windows (the field's, swipe selection's) read it too while it is the keyboard's.
import { keyClockAt } from 'libyoumo_ohos.so';
import { Clock, KeyClock } from '../../../main/ets/ime/Touches';

class Due {
  readonly id: number;
  readonly at: number;
  readonly f: () => void;

  constructor(id: number, at: number, f: () => void) {
    this.id = id;
    this.at = at;
    this.f = f;
  }
}

export class VirtualClock implements KeyClock {
  private time: number;
  private next: number = 1;
  private dues: Due[] = [];

  constructor(start: number = 1000000) {
    this.time = start;
  }

  now(): number {
    return this.time;
  }

  later(f: () => void, ms: number): number {
    const id = this.next++;
    this.dues.push(new Due(id, this.time + Math.max(0, ms), f));
    return id;
  }

  stop(id: number): void {
    this.dues = this.dues.filter((d: Due) => d.id !== id);
  }

  /** Time on by ms, each timer due by then run at its own time, those it sets too. */
  advance(ms: number): void {
    const end = this.time + ms;
    for (;;) {
      const due = this.dues.filter((d: Due) => d.at <= end).sort((a: Due, b: Due) => a.at - b.at || a.id - b.id)[0];
      if (due === undefined) {
        break;
      }
      this.stop(due.id);
      this.time = Math.max(this.time, due.at);
      this.tellRust();
      due.f();
    }
    this.time = end;
    this.tellRust();
  }

  /** Rust's windows on this clock's time, if it is the keyboard's. */
  tellRust(): void {
    if (Clock.current === this) {
      keyClockAt(this.time);
    }
  }

  pending(): number {
    return this.dues.length;
  }
}
