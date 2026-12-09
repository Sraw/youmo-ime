// What handwriting keeps beside the Rust pad: 手写 as the user last turned it, and the field what is written may go into.
import { hilog } from '@kit.PerformanceAnalysisKit';

const DOMAIN = 0x5970;
const TAG = 'youmo';

/** 手写 as last turned, from the tap till it is stored: till then the settings may not read, or take no write. */
export class InkSwitch {
  private turned: boolean | undefined = undefined;
  private readonly put: (on: boolean) => Promise<void>;

  constructor(put: (on: boolean) => Promise<void>) {
    this.put = put;
  }

  turn(on: boolean): void {
    this.turned = on;
    this.store();
  }

  /** The settings were read anew and say [read]. */
  after(read: boolean): boolean {
    const on = this.turned ?? read;
    this.store();
    return on;
  }

  private store(): void {
    const on = this.turned;
    if (on === undefined) {
      return;
    }
    this.put(on).then(() => {
      if (this.turned === on) {
        this.turned = undefined;
      }
    }).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'handwriting kept: %{public}s', e.message));
  }
}

/**
 * Whether what is written, shown and not in the field yet, may go in without a key of the user's. An app may put another
 * field under the keyboard and not say so, and a text put in replaces what is selected: it goes into the text it was
 * written for, nothing selected, and is dropped where that is not sure. A selection's own text is in no read, so it shows.
 */
export class WrittenFor {
  private shown: boolean = false;
  private text: string | null = null;
  private readonly read: () => string | null;

  /** [read]: all of the field's text but what is selected, null where it does not read. */
  constructor(read: () => string | null) {
    this.read = read;
  }

  /** Something written is shown. [settled]: the field has told every write made here. */
  began(settled: boolean): void {
    this.shown = true;
    this.told(settled);
  }

  told(settled: boolean): void {
    if (this.shown && this.text === null && settled) {
      this.text = this.read();
    }
  }

  /** The keyboard wrote into the field, what is written still shown. */
  wrote(): void {
    this.text = null;
  }

  /** Nothing is shown any more. */
  done(): void {
    this.shown = false;
    this.text = null;
  }

  /** The cursor moved. In an empty field it cannot: it is another one, was emptied, or does not tell its text. */
  moved(): boolean {
    return this.text !== null && this.text.length > 0 && this.read() === this.text;
  }

  /** The keyboard is put away from the field under it: only another text than was written for is not its. */
  leaves(): boolean {
    const now = this.text === null ? null : this.read();
    return now === null || now === this.text;
  }
}
