// The order a restore's, an undo's or a giving up's steps are done in, and what a failure at any of them leaves; Restores
// does each on the phone.
import type { BackupPending } from 'libyoumo_ohos.so';
import { KEYBOARD_BUSY } from './BackupTexts';

// the engine's own step: its 退回恢复前
export const REVERT = 'learning';

export interface TurnDoors {
  // a restore or an undo committed and not over
  committed: () => boolean;
  // [work] with no engine on the learning; throws where the keyboard does not let go of it
  held: (work: () => Promise<void>) => Promise<void>;
  // noted, and no longer, that the files may be others with the keyboard not told
  begin: () => Promise<void>;
  // [placed]: false where nothing was changed
  over: (placed: boolean) => Promise<void>;
  begins: (turn: string, step: string) => Promise<boolean>;
  write: (step: string, p: BackupPending) => Promise<void>;
  // false: no engine opens
  revert: () => Promise<boolean>;
  done: (turn: string, step: string) => Promise<BackupPending>;
  failed: (turn: string) => Promise<void>;
  recover: () => Promise<BackupPending>;
  // the base's dictionaries compiled where they are others now: a backup has them without merged.ymd. Not waited for;
  // the app ended in it, its next start does it
  compile: () => void;
  warn: (what: string, e: Error) => void;
}

// what the app's start looks at and does of a restore its last process may have left
export interface StartDoors {
  committed: () => boolean;
  // a restore's or an undo's files there
  anyLeft: () => boolean;
  goOn: () => Promise<void>;
  recover: () => Promise<BackupPending>;
  setPending: (p: BackupPending | undefined) => void;
  // the settings' note that a restore's files may be in place
  restoring: () => boolean;
  over: () => Promise<void>;
  // what is in place now has its learning merged ([mergeLeft])
  merge: () => Promise<void>;
  // as TurnDoors'
  compile: () => void;
}

// a restored learning merged by the app, for its imported words past the keyboard's memory to be let go
export interface MergeDoors {
  // one waits, or was merged by the keyboard and not looked at since
  waits: () => boolean;
  // how many went, undefined where the disk refused; an error: the learning still waits
  merge: () => Promise<number | undefined>;
  warn: (e: Error) => void;
}

// how many of its imported words were let go; undefined: they could not be
export async function mergeLeft(doors: MergeDoors): Promise<number | undefined> {
  if (!doors.waits()) {
    return 0;
  }
  try {
    return await doors.merge();
  } catch (e) {
    doors.warn(e as Error);
    return 0;
  }
}

// a committed restore gone on with; else what is left swept, and a note of one no longer there cleared. Then what the last
// process did not compile
export async function recoverAtStart(doors: StartDoors): Promise<void> {
  try {
    await recoverFiles(doors);
    await doors.merge();
  } finally {
    doors.compile();
  }
}

async function recoverFiles(doors: StartDoors): Promise<void> {
  if (doors.committed()) {
    await doors.goOn();
    return;
  }
  doors.setPending(undefined);
  if (doors.anyLeft()) {
    const p = await doors.recover();
    doors.setPending(p.stillPending ? p : undefined);
  }
  if (doors.restoring()) {
    await doors.over();
  }
}

export class RestoreTurn {
  private readonly doors: TurnDoors;
  // what was still to be done before this turn
  private readonly before: BackupPending | undefined;
  private at: BackupPending | undefined = undefined;

  constructor(doors: TurnDoors, before: BackupPending | undefined) {
    this.doors = doors;
    this.before = before;
  }

  // throws only with nothing changed; what is committed is done, or told as still to be
  async run(commit: () => Promise<BackupPending>): Promise<BackupPending> {
    let busy = false;
    try {
      await this.doors.held(async () => {
        await this.begin();
        this.at = await commit();
        await this.settle();
      });
      busy = !await this.revert();
    } catch (e) {
      if (this.at === undefined && !this.doors.committed()) {
        await this.tried('over', () => this.doors.over(false));
        throw e as Error;
      }
      busy = (e as Error).message === KEYBOARD_BUSY;
      this.doors.warn('committed', e as Error);
    }
    const p = this.left(busy);
    await this.tried('over', () => this.doors.over(true));
    this.doors.compile();
    return p;
  }

  private async tried(what: string, work: () => Promise<void>): Promise<void> {
    try {
      await work();
    } catch (e) {
      this.doors.warn(what, e as Error);
    }
  }

  // a full disk does not keep what is committed from being gone on with, or given up
  private async begin(): Promise<void> {
    try {
      await this.doors.begin();
    } catch (e) {
      if (!this.doors.committed()) {
        throw e as Error;
      }
      this.doors.warn('begin', e as Error);
    }
  }

  // the steps asked for but the engine's, which holds the learning itself
  private async settle(): Promise<void> {
    while (true) {
      const p = this.at;
      const step = p?.steps.find((s: string) => s !== REVERT);
      if (p === undefined || step === undefined) {
        return;
      }
      try {
        if (await this.doors.begins(p.turn, step)) {
          await this.doors.write(step, p);
        }
        this.at = await this.doors.done(p.turn, step);
      } catch (e) {
        this.doors.warn(step, e as Error);
        await this.tried('failed', () => this.doors.failed(p.turn));
        this.at = await this.doors.recover();
        return;
      }
    }
  }

  // false where the keyboard is in its way
  private async revert(): Promise<boolean> {
    const p = this.at;
    if (p === undefined || !p.steps.includes(REVERT)) {
      return true;
    }
    let free = true;
    try {
      if (!await this.doors.begins(p.turn, REVERT) || await this.doors.revert()) {
        this.at = await this.doors.done(p.turn, REVERT);
        return true;
      }
    } catch (e) {
      free = (e as Error).message !== KEYBOARD_BUSY;
      this.doors.warn(REVERT, e as Error);
    }
    await this.tried('failed', () => this.doors.failed(p.turn));
    return free;
  }

  private left(busy: boolean): BackupPending {
    const p = this.at ?? this.before;
    const still = this.doors.committed() || (this.at?.stillPending ?? true);
    return {
      steps: p?.steps ?? [], turn: p?.turn ?? '', stillPending: still, didSteps: p?.didSteps ?? false, fails: p?.fails ?? 0,
      canAbandon: p?.canAbandon ?? false, abandoning: p?.abandoning ?? false, notBack: p?.notBack ?? [], unreadable: p?.unreadable ?? false,
      kept: p?.kept ?? [], reason: busy ? KEYBOARD_BUSY : p?.reason
    };
  }
}
