// The keyboard's side of 剪贴板记录 (ClipRead): the pasteboard is looked at as the panel shows and heard while it is up,
// never while it is down; what was just copied is hinted at on the bar (Toolbar), as Android's clip suggestion.
import { common } from '@kit.AbilityKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { pasteboard, systemDateTime } from '@kit.BasicServicesKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { clipRecent } from 'libyoumo_ohos.so';
import { CLIP_ON_AT, ClipMarks, ClipRead } from '../common/ClipRead';
import { notWhole } from '../common/ClipTake';
import { pasteboardGranted } from '../common/PasteboardGrant';
import { cleaned, CLIPBOARD, clipsChanged, pasteboardCopied, splitClip } from './ClipboardPanel';
import { BAR_FOLD, SUMS } from './SumOffer';
import { Typing } from './Typing';

const DOMAIN = 0x5970;
const TAG = 'youmo';

/** What the bar's hint stands for: its whole text, its clip in 最近 (undefined for none), and whether it shows as dots. */
export class ClipHint {
  text: string = '';
  id: number | undefined = undefined;
  masked: boolean = false;
}

export const CLIP_HINT: ClipHint = new ClipHint();

let context: common.Context | undefined = undefined;
let listening = false;
let timer = -1;

// the bar's clock (IdleBar's wake_at), as Android's uptimeMillis
export function barNow(): number {
  return systemDateTime.getUptime(systemDateTime.TimeType.ACTIVE);
}

/** The hint's time anew after a change of the fold's: dropped when it is up. */
export function timeClipHint(): void {
  clearTimeout(timer);
  const at = BAR_FOLD.clipWakeAt();
  if (at !== null) {
    timer = setTimeout(() => {
      BAR_FOLD.dropClip();
      SUMS.turns++;
    }, Math.max(0, at - barNow()));
  }
}

function dropClipHint(): void {
  BAR_FOLD.dropClip();
  timeClipHint();
  SUMS.turns++;
}

/** Those of 最近 just deleted: a hint of one of them goes with it. */
export function clipsDeleted(ids: number[]): void {
  if (CLIP_HINT.id !== undefined && ids.includes(CLIP_HINT.id)) {
    dropClipHint();
  }
}

// as the panel's paste button keeps one; the id of the kept clip
function keep(text: string): number | undefined {
  CLIPBOARD.copies++;
  const s = Typing.settingsNow();
  const kept = s.clipboardClearUrls ? cleaned(text) : text;
  try {
    const clips = Typing.clips();
    const id = clips?.add(kept, Date.now(), s.clipboardLimit) ?? undefined;
    if (id !== undefined) {
      clipsChanged();
    }
    return id;
  } catch (e) {
    hilog.error(DOMAIN, TAG, 'clipboard: %{public}s', (e as Error).message);
    return undefined;
  }
}

const READ: ClipRead = new ClipRead({
  allowed: () => context !== undefined && Typing.settingsNow().clipboardOn && pasteboardGranted(context),
  copies: () => {
    try {
      return pasteboard.getSystemPasteboard().getChangeCount();
    } catch (e) {
      return -1;
    }
  },
  read: () => pasteboardCopied(),
  shown: () => Typing.shown.showing,
  password: () => Typing.inPassword(),
  keep: keep,
  hint: (text: string, id: number | undefined, masked: boolean) => {
    if (!Typing.settingsNow().clipboardSuggestion) {
      return;
    }
    CLIP_HINT.text = text;
    CLIP_HINT.id = id;
    CLIP_HINT.masked = masked;
    BAR_FOLD.copied(false, barNow());
    timeClipHint();
    SUMS.turns++;
  },
  recent: (at: number) => clipRecent(at, Date.now()),
  now: () => Date.now(),
  onAt: () => {
    try {
      const at = Number(Typing.dataFiles()?.read(CLIP_ON_AT));
      return Number.isFinite(at) ? at : 0;
    } catch (e) {
      return 0;
    }
  },
  recall: () => {
    try {
      const told = fs.readTextSync(marksFile()).split(' ').map(Number);
      const taken = told[0];
      const offAt = told[1];
      return {
        taken: Number.isFinite(taken) && taken > 0 ? taken : undefined, offAt: Number.isFinite(offAt) ? offAt : 0,
        off: told[2] === 1
      };
    } catch (e) {
      return { offAt: 0 };
    }
  },
  note: (marks: ClipMarks) => {
    try {
      const file = fs.openSync(marksFile(), fs.OpenMode.CREATE | fs.OpenMode.WRITE_ONLY | fs.OpenMode.TRUNC);
      try {
        fs.writeSync(file.fd, `${marks.taken ?? 0} ${marks.offAt} ${marks.off === true ? 1 : 0}`);
      } finally {
        fs.closeSync(file);
      }
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'clip marks: %{public}s', (e as Error).message);
    }
  }
});

// in the keyboard's own sandbox: nothing of the copy, only the pasteboard's mark of it and a time
function marksFile(): string {
  return `${context?.filesDir ?? ''}/clip-marks`;
}

const changed = (): void => {
  look(true);
};

function look(fresh: boolean): void {
  READ.look(fresh).catch((e: Error) => hilog.error(DOMAIN, TAG, 'clipboard read: %{public}s', e.message));
}

/** The panel shows: what was copied meanwhile is taken in, and each copy while it is up. */
export function clipWatchShown(of: common.Context): void {
  context = of;
  Typing.pastedText = async () => {
    const text = pasteboardGranted(of) ? (await pasteboardCopied()).text : undefined;
    return CLIP_HINT.masked && text === CLIP_HINT.text ? undefined : text;
  };
  if (!listening) {
    try {
      pasteboard.getSystemPasteboard().on('update', changed);
      listening = true;
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'pasteboard update: %{public}s', (e as Error).message);
    }
  }
  look(false);
}

/** A field started while the panel is up: the settings are read anew by then. */
export function clipWatchField(): void {
  if (listening && Typing.shown.showing) {
    look(false);
  }
}

/** The panel is down: nothing is read till it shows again. */
export function clipWatchHidden(): void {
  if (listening) {
    listening = false;
    try {
      pasteboard.getSystemPasteboard().off('update', changed);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'pasteboard update: %{public}s', (e as Error).message);
    }
  }
}

/** The hint tapped: its text goes in, as a paste from 最近 would. */
export function takeClipHint(): void {
  const id = CLIP_HINT.id;
  if (Typing.runsLines(CLIP_HINT.text)) {
    return;
  }
  const wrote = Typing.text(CLIP_HINT.text, '', false, CLIP_HINT.masked);
  // none of it in, the hint stays to be tapped again; part of it, another tap would put that in twice
  if (wrote !== 'none') {
    dropClipHint();
  }
  if (wrote !== 'all') {
    Typing.tell(notWhole(wrote));
    return;
  }
  if (Typing.settingsNow().clipboardUsedFirst && id !== undefined) {
    try {
      Typing.clips()?.used([id], Date.now());
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'clipboard: %{public}s', (e as Error).message);
    }
  }
}

/** Held long: 切词 of it, but where its dots hide it. */
export function splitClipHint(): void {
  if (CLIP_HINT.masked) {
    return;
  }
  const text = CLIP_HINT.text;
  const id = CLIP_HINT.id;
  dropClipHint();
  splitClip(text, id);
}
