// What is on screen filled in from variables, kept current (Android's LiveVariables): one timer, set only while some are
// in sight and for when they may next change, and then only those that did are drawn again.
import { fillIn, LiveTexts, LiveWord } from 'libyoumo_ohos.so';
import { clockOf } from './KeyRules';
import { Clock } from './Touches';

// the timer runs by another clock than the wall's: a hair early, it would find nothing changed and be set again
const LATE_MS = 4;

export class LiveVariables {
  /** The wall clock, the device's or a test's. */
  static wall: () => Date = () => new Date();

  private readonly texts: LiveTexts = new LiveTexts();
  private readonly redraws: Map<string, () => void> = new Map();
  private timer: number = -1;
  // when it goes off, by the wall clock; -1 none
  private at: number = -1;
  /** How often the timer went off, for the tests. */
  wakeups: number = 0;

  static clock(): number {
    return clockOf(LiveVariables.wall());
  }

  get waits(): boolean {
    return this.at >= 0;
  }

  /** [by] shows [templates] from now on; [redraw] as one of them says another. [clock] as read before they were filled in. */
  show(by: string, templates: string[], clock: number, redraw: () => void): void {
    if (templates.length === 0 && !this.redraws.has(by)) {
      return;
    }
    if (templates.length === 0) {
      this.redraws.delete(by);
    } else {
      this.redraws.set(by, redraw);
    }
    this.texts.show(by, templates, clock);
    this.settle();
  }

  none(by: string): void {
    this.show(by, [], 0, () => {});
  }

  /** The page that showed it all is. */
  gone(): void {
    Array.from(this.redraws.keys()).forEach((by: string) => this.none(by));
  }

  /** Whether the keyboard is on screen. */
  seen(on: boolean): void {
    this.texts.seen(on);
    if (on) {
      this.redrawn();
    }
    this.settle();
  }

  private redrawn(): void {
    this.texts.turn(LiveVariables.clock()).forEach((by: string) => this.redraws.get(by)?.());
  }

  private settle(): void {
    const now = LiveVariables.wall().getTime();
    const wait = this.texts.wait(now);
    const then = wait < 0 ? -1 : now + wait;
    if (then === this.at) {
      return;
    }
    if (this.at >= 0) {
      Clock.stop(this.timer);
    }
    this.at = then;
    if (then >= 0) {
      this.timer = Clock.later(() => {
        this.wakeups++;
        this.at = -1;
        this.redrawn();
        this.settle();
      }, wait + LATE_MS);
    }
  }
}

/** The keyboard's: its keys, candidates, columns and popups, or the hardware keyboard's window. */
export const LIVE: LiveVariables = new LiveVariables();

/** A word's text now, and how much smaller it is drawn to keep to its cell. */
interface NowDrawn {
  text: string;
  fit: number;
}

/** The current text of what a List shows, apart from its items: one that ticks is no other item, and a finger on it stays. */
@ObservedV2
export class NowShown {
  // a column's by its template
  @Trace private filled: Map<string, string> = new Map();
  // a candidate's by its place in the list
  @Trace private words: Map<number, NowDrawn> = new Map();

  /** A column's item. */
  label(template: string, label: string): string {
    return template === '' ? label : this.filled.get(template) ?? label;
  }

  /** A candidate, listed as [text]. */
  word(index: number, text: string): string {
    return this.words.get(index)?.text ?? text;
  }

  fit(index: number): number {
    return this.words.get(index)?.fit ?? 1;
  }

  /** Another list of candidates. */
  listed(): void {
    if (this.words.size > 0) {
      this.words.clear();
    }
  }

  /** The items [by] has in sight. */
  labels(by: string, templates: string[]): void {
    const live = templates.filter((t: string) => t !== '');
    const clock = LiveVariables.clock();
    live.forEach((t: string) => this.setLabel(t, fillIn(t, clock)));
    LIVE.show(by, live, clock, () => this.labels(by, live));
  }

  private setLabel(template: string, text: string): void {
    if (this.filled.get(template) !== text) {
      this.filled.set(template, text);
    }
  }

  /** The candidates [by] has in sight; [now] asks the engine for one's text, [wide] measures it. */
  candidates(by: string, words: LiveWord[], now: (index: number) => string | null, wide: (index: number, text: string) => number): void {
    if (words.length === 0) {
      LIVE.none(by);
      return;
    }
    const clock = LiveVariables.clock();
    words.forEach((w: LiveWord) => {
      const text = now(w.index);
      if (text !== null && text !== this.word(w.index, w.text)) {
        this.words.set(w.index, { text: text, fit: text === w.text ? 1 : Math.min(1, wide(w.index, w.text) / Math.max(1, wide(w.index, text))) });
      }
    });
    LIVE.show(by, words.map((w: LiveWord) => w.template), clock, () => this.candidates(by, words, now, wide));
  }
}

export const NOW: NowShown = new NowShown();
