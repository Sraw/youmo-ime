// 剪贴板记录 by the keyboard itself (READ_PASTEBOARD): what was copied goes into 最近 and is hinted at on the bar, as
// Android's ClipboardManager hears each copy. HarmonyOS lets the keyboard read only while it is up, so a copy made while it
// was down is taken in when it comes up; with 记录剪贴板历史 off or no grant nothing is read.

/** What the pasteboard holds: its text (undefined for none), when it was copied (wall-clock ms) and the pasteboard's own
 *  mark of that copy, where told; none of them where it could not be read. */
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
  // when the app's 剪贴板 page last turned 记录剪贴板历史 on or got the grant there (wall-clock ms, 0 for never): what
  // was copied before that is not taken in, though the keyboard never came up while it was off. Turned on another way
  // (a restore, the system's settings), ClipMarks.off tells instead
  onAt: () => number;
  // ClipMarks kept past the keyboard's process, which the system stops and starts again often
  recall: () => ClipMarks;
  note: (marks: ClipMarks) => void;
}

/** `taken`: the pasteboard's mark of the copy last taken in (or left out as the switch came on), which would else be
 *  taken in again, first in 最近 again;
 *  `offAt`: when the keyboard last found it not allowed (wall-clock ms), a copy from before not taken in; `off`: it was
 *  not allowed at the last look. */
export interface ClipMarks {
  taken?: number;
  offAt: number;
  off?: boolean;
}

/** The app's note of [ClipReadHost.onAt], in the data group's directory: the keyboard's own sandbox is not the app's. */
export const CLIP_ON_AT = 'clip-on-at';

/** 最近's limit: the clips over it go once it is kept, as with the old one still there they would be lost for nothing. */
export async function limitClips(keep: () => Promise<void>, trim: () => void): Promise<void> {
  await keep();
  trim();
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
      // no copy since the last look leaves offAt as true as it was: not written at each showing. Turned on by the
      // app's page since, it is off anew
      if (copies !== this.seen || marks.off !== true || host.onAt() > marks.offAt) {
        this.seen = copies;
        marks.offAt = host.now();
        marks.off = true;
        host.note(marks);
      }
      return;
    }
    const justOn = marks.off === true;
    if (justOn) {
      marks.off = false;
      // on since the last look, not by the app's page: when is not known, so nothing copied till now is taken in
      if (host.onAt() <= marks.offAt) {
        marks.offAt = host.now();
      }
      host.note(marks);
    }
    // just on, the copy seen while off is read too: its stamp noted as taken keeps the next process from taking it in
    if (copies === this.seen && !justOn) {
      return;
    }
    this.seen = copies;
    const copied = await host.read();
    const text = copied.text;
    if (text === undefined && copied.stamp === undefined) {
      // read again at the next look, unless another copy was looked at meanwhile
      if (this.seen === copies) {
        this.seen = undefined;
        if (justOn) {
          marks.off = true;
          host.note(marks);
        }
      }
      return;
    }
    // found as it comes on and of no known time, it may be from while it was off: not taken in, by the next process
    // neither (a read that gives text always gives a stamp)
    if (justOn && copied.at === undefined) {
      if (copied.stamp !== undefined) {
        marks.taken = copied.stamp;
        host.note(marks);
      }
      return;
    }
    if (text === undefined || text.trim().length === 0 || copied.stamp !== undefined && copied.stamp === marks.taken ||
      copied.at !== undefined && copied.at <= Math.max(marks.offAt, host.onAt())) {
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

// a minute of ms: how far a wall-clock time may stray past the boot or now
const WALL_SLACK_MS = 60 * 1000;
const YEAR_MS = 365 * 24 * 3600 * 1000;

/** PasteDataProperty.timestamp as wall-clock ms: ns since boot less the time asleep (`activeNs`; the emulator's was 80 s
 *  short of the time since boot with it), a wall-clock ms one taken as it is; undefined where it is neither. Wall-clock
 *  only between the boot and now: about 30 minutes awake, the ns since boot come near now's ms. One up to a year past
 *  now is from before the clock was set back, not on this clock: as ns it would be from a half minute near 30 minutes
 *  awake. */
export function copiedAt(timestamp: number, now: number, activeNs: number, sinceBootMs: number): number | undefined {
  if (timestamp >= now - sinceBootMs - WALL_SLACK_MS && timestamp <= now + WALL_SLACK_MS) {
    return timestamp;
  }
  if (timestamp > now && timestamp <= now + YEAR_MS) {
    return undefined;
  }
  return timestamp > 0 && timestamp <= activeNs ? now - (activeNs - timestamp) / 1e6 : undefined;
}
