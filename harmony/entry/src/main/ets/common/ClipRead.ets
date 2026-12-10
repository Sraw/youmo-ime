// 剪贴板记录 by the keyboard itself (READ_PASTEBOARD): what was copied goes into 最近 and is hinted at on the bar, as
// Android's ClipboardManager hears each copy. HarmonyOS lets the keyboard read only while it is up, so a copy made while it
// was down is taken in when it comes up; with 记录剪贴板历史 off or no grant nothing is read.

/** What the pasteboard holds: its text (undefined for none), when it was copied (wall-clock ms) and the pasteboard's own
 *  mark of that copy, where told. */
export interface Copied {
  text?: string;
  at?: number;
  stamp?: number;
}

export interface ClipReadHost {
  // 记录剪贴板历史 on and READ_PASTEBOARD granted
  allowed: () => boolean;
  // the pasteboard's count of copies, which tells a new one without reading it
  copies: () => number;
  read: () => Promise<Copied>;
  // the keyboard is up
  shown: () => boolean;
  password: () => boolean;
  // its id in 最近, undefined where it was not kept
  keep: (text: string) => number | undefined;
  // `masked`: dots, and no 切词 that would show them
  hint: (text: string, id: number | undefined, masked: boolean) => void;
  // copied at, still worth a hint
  recent: (at: number) => boolean;
  // wall-clock ms
  now: () => number;
  // ClipMarks kept past the keyboard's process, which the system stops and starts again often
  recall: () => ClipMarks;
  note: (marks: ClipMarks) => void;
}

/** `taken`: the pasteboard's mark of the copy last taken in, which would else be taken in again, first in 最近 again;
 *  `offAt`: when the keyboard last found it not allowed (wall-clock ms), a copy from before not taken in. */
export interface ClipMarks {
  taken?: number;
  offAt: number;
}

export class ClipRead {
  private readonly host: ClipReadHost;
  // the count of copies last looked at: the same copy is not read twice
  private seen: number | undefined = undefined;
  // the pasteboard's count starts again when its service does, which it does when idle: the copy last taken in is
  // known by its own mark too
  private marks: ClipMarks | undefined = undefined;

  constructor(host: ClipReadHost) {
    this.host = host;
  }

  /** The keyboard came up, or (`fresh`) the pasteboard changed while it is up. */
  async look(fresh: boolean): Promise<void> {
    const host = this.host;
    const copies = host.copies();
    // copied while off: Android heard nothing of it, so it is not taken in once the switch is on
    const marks = this.marks ?? host.recall();
    this.marks = marks;
    if (!host.allowed()) {
      this.seen = copies;
      marks.offAt = host.now();
      host.note(marks);
      return;
    }
    if (copies === this.seen) {
      return;
    }
    this.seen = copies;
    const copied = await host.read();
    const text = copied.text;
    if (text === undefined || text.trim().length === 0 || copied.stamp !== undefined && copied.stamp === marks.taken ||
      copied.at !== undefined && copied.at <= marks.offAt) {
      return;
    }
    if (copied.stamp !== undefined) {
      marks.taken = copied.stamp;
      host.note(marks);
    }
    // no copy is marked sensitive here: one read in a password field is taken for a password, shown as dots, not kept
    const password = host.password();
    const id = password ? undefined : host.keep(text);
    if (host.shown() && (fresh || copied.at !== undefined && host.recent(copied.at))) {
      host.hint(text, id, password);
    }
  }
}
