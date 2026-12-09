// 粘贴 by the system's button: the pasteboard's text comes later, when the field or the panel may be another.

/** A PasteDataRecord's, each undefined where it has none. */
export interface ClipRecord {
  plain?: string;
  html?: string;
  uri?: string;
}

export interface ClipText {
  text?: string;
  // its text is still to be read out of it
  html?: string;
}

/** What of the records is text: the plain one, else a page's piece, else a web address. A picture's or a file's address
 *  (which PasteDataRecord.toPlainText gives as text) is none, as Android's. */
export function clipText(records: ClipRecord[]): ClipText {
  const first = (of: (r: ClipRecord) => string | undefined): string | undefined => records.map(of)
    .find((t: string | undefined) => t !== undefined && t.length > 0);
  const text = first((r: ClipRecord) => r.plain);
  const html = text === undefined ? first((r: ClipRecord) => r.html) : undefined;
  return { text: text ?? (html === undefined ? first((r: ClipRecord) => /^https?:/i.test(r.uri ?? '') ? r.uri : undefined) : undefined), html: html };
}

/** How much of a text the field took. */
export type Wrote = 'all' | 'some' | 'none';

/** Said of a text the field did not take whole: typed again, the part that went in would be there twice. */
export function notWhole(wrote: Wrote): string {
  return wrote === 'some' ? '只上屏了前一部分' : '没能上屏';
}

export interface ClipTakeHost {
  // undefined for no text
  read: () => Promise<string | undefined>;
  // the field's count
  field: () => number;
  // the panel is
  open: () => boolean;
  password: () => boolean;
  // 记录剪贴板历史
  records: () => boolean;
  // false where the field did not take it whole
  type: (text: string) => boolean;
  keep: (text: string) => void;
  say: (said: string) => void;
  done: () => void;
}

export class ClipTake {
  private readonly host: ClipTakeHost;
  private last: number = 0;
  // the field a text is on its way to
  private field: number | undefined = undefined;

  constructor(host: ClipTakeHost) {
    this.host = host;
  }

  /** The panel closed: a text on its way goes nowhere. */
  drop(): void {
    this.last++;
    this.field = undefined;
  }

  async take(): Promise<void> {
    const host = this.host;
    const field = host.field();
    if (this.field === field) {
      host.say('正在读剪贴板');
      return;
    }
    const id = ++this.last;
    this.field = field;
    const text = await host.read();
    if (id !== this.last) {
      return;
    }
    this.field = undefined;
    if (field !== host.field() || !host.open()) {
      return;
    }
    if (text === undefined || text.length === 0) {
      host.say('剪贴板里没有文字');
      return;
    }
    if (!host.type(text)) {
      return;
    }
    if (host.records() && !host.password()) {
      host.keep(text);
    }
    host.done();
  }
}
