// Android's WordOfferGate: a table's or 笔画's words to remember, up after a pause in the typing.
import type { OfferedWord, WordOffer } from 'libyoumo_ohos.so';
import { Timers } from './Touches';

/** Longer than between characters typed on, shorter than stopping to look. */
const PAUSE_MS = 800;
/** Up this long, an offer was read and left: not offered again in the field. */
const SEEN_MS = 1000;

/** One of an offer's words, by its place there, which a tap names. */
export interface Offered {
  id: number;
  index: number;
  word: OfferedWord;
}

/** What the offers need around them; [before] the field's text before the cursor, null where it is not read. */
export interface OfferHost {
  before: () => string | null;
  show: (words: Offered[]) => void;
  seen: (id: number) => void;
}

export class WordOffers {
  private readonly timers: Timers;
  private readonly host: OfferHost;
  private last: number | undefined = undefined;
  private waiting: WordOffer | undefined = undefined;
  private timer: number = -1;
  private held: boolean = false;

  constructor(timers: Timers, host: OfferHost) {
    this.timers = timers;
    this.host = host;
  }

  /** A reply's offer, undefined for none: another one, or none, takes the last off. */
  told(offer: WordOffer | undefined): void {
    if (offer?.id === this.last) {
      return;
    }
    this.last = offer?.id;
    this.waiting = offer;
    this.host.show([]);
    this.pause();
  }

  /** Whether a finger is on the keys: no pause while one is. */
  touched(down: boolean): void {
    this.held = down;
    if (this.waiting !== undefined) {
      this.pause();
    }
  }

  /** The engine let go of its offers (another input method, a new engine), and may number from the same one again. */
  forget(): void {
    this.told(undefined);
  }

  private pause(): void {
    this.timers.stop(this.timer);
    if (this.waiting !== undefined && !this.held) {
      this.timer = this.timers.later(() => this.due(), PAUSE_MS);
    }
  }

  // only words the field reads back before the cursor: a tap checks it, so another would do nothing
  private due(): void {
    const offer = this.waiting;
    this.waiting = undefined;
    const before = this.host.before();
    if (offer === undefined || before === null) {
      return;
    }
    const words: Offered[] = [];
    offer.words.forEach((w: OfferedWord, i: number) => {
      if (before.endsWith(w.text)) {
        words.push({ id: offer.id, index: i, word: w });
      }
    });
    if (words.length > 0) {
      this.host.show(words);
      this.timer = this.timers.later(() => this.host.seen(offer.id), SEEN_MS);
    }
  }
}
