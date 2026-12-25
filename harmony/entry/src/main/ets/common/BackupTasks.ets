// The backup's calls (libyoumo_ohos.so's Backups), each in a taskpool's task with its own door.
import { taskpool } from '@kit.ArkTS';
import {
  BackupCaps, BackupLocal, BackupOwn, BackupPending, BackupPreview, BackupRoots, Backups, BackupStep, BackupSummary, BackupUndoInfo, Engine
} from 'libyoumo_ohos.so';
import { learningCopy, LearningEngine, onLearning } from './LearningEngine';

export interface Exported {
  summary: BackupSummary;
  learning: boolean;
  favorites: boolean;
}

@Concurrent
function exportTask(roots: BackupRoots, launch: string, caps: BackupCaps, own: BackupOwn, engine: LearningEngine | null, out: string): Exported {
  const learning = engine === null ? undefined : learningCopy(engine, `${out}.words`);
  const summary = new Backups(roots, launch).export(caps, own, learning ?? null, out);
  return { summary: summary, learning: learning !== undefined, favorites: true };
}

@Concurrent
function revertTask(engine: LearningEngine): boolean {
  return onLearning<boolean>(engine, (e: Engine) => {
    e.revertWords();
    return true;
  }) ?? false;
}

@Concurrent
function mergeTask(engine: LearningEngine): number {
  return onLearning<number>(engine, (e: Engine) => {
    try {
      return e.trimRestored(engine.dir);
    } catch (e) {
      return -1;
    }
  }) ?? 0;
}

@Concurrent
function inspectTask(roots: BackupRoots, launch: string, file: string, caps: BackupCaps, owner: string): BackupPreview {
  return new Backups(roots, launch).inspect(file, caps, owner);
}

@Concurrent
function commitTask(roots: BackupRoots, launch: string, owner: string, local: BackupLocal, extra: BackupStep[]): BackupPending {
  const b = new Backups(roots, launch);
  b.prepare(owner, local, extra);
  return b.commit(owner);
}

@Concurrent
function undoTask(roots: BackupRoots, launch: string, owner: string, local: BackupLocal): BackupPending {
  return new Backups(roots, launch).undo(owner, local);
}

@Concurrent
function undoInfoTask(roots: BackupRoots, launch: string): BackupUndoInfo | null {
  return new Backups(roots, launch).undoInfo();
}

@Concurrent
function dropUndoTask(roots: BackupRoots): void {
  new Backups(roots, null).dropUndo();
}

@Concurrent
function recoverTask(roots: BackupRoots, launch: string | null): BackupPending {
  return new Backups(roots, launch).recover();
}

@Concurrent
function abandonTask(roots: BackupRoots, launch: string): BackupPending {
  return new Backups(roots, launch).abandon();
}

@Concurrent
function beginsTask(roots: BackupRoots, launch: string, turn: string, step: string): boolean {
  return new Backups(roots, launch).platformStepBegins(turn, step);
}

@Concurrent
function doneTask(roots: BackupRoots, launch: string, turn: string, step: string): BackupPending {
  return new Backups(roots, launch).platformStepDone(turn, step);
}

@Concurrent
function leaveThemeTask(roots: BackupRoots, launch: string, owner: string, id: string): string[] {
  return new Backups(roots, launch).leaveTheme(owner, id);
}

// what returns nothing
@Concurrent
function tellTask(roots: BackupRoots, launch: string, what: string, name: string, arg: string): void {
  const b = new Backups(roots, launch);
  switch (what) {
    case 'failed':
      b.platformStepFailed(name, arg === 'NoRoom');
      break;
    case 'heartbeat':
      b.heartbeat(name);
      break;
    case 'discard':
      b.discard(name);
      break;
    case 'dropUndo':
      b.dropUndo();
      break;
    case 'dropKept':
      b.dropKept();
      break;
    default:
      throw new Error(what);
  }
}

// a task's error comes back with its class before the message
async function ran(task: Promise<Object>): Promise<Object> {
  try {
    return await task;
  } catch (e) {
    throw new Error((e as Error).message.replace(/^(\w*Error: )+/, ''));
  }
}

export class BackupTasks {
  readonly roots: BackupRoots;
  private readonly launch: string;

  constructor(roots: BackupRoots, launch: string) {
    this.roots = roots;
    this.launch = launch;
  }

  async export(caps: BackupCaps, own: BackupOwn, engine: LearningEngine | undefined, out: string): Promise<Exported> {
    return await ran(taskpool.execute(exportTask, this.roots, this.launch, caps, own, engine ?? null, out)) as Exported;
  }

  static async revert(engine: LearningEngine): Promise<boolean> {
    return await ran(taskpool.execute(revertTask, engine)) as boolean;
  }

  // undefined: the disk refused
  static async merge(engine: LearningEngine): Promise<number | undefined> {
    const dropped = await ran(taskpool.execute(mergeTask, engine)) as number;
    return dropped < 0 ? undefined : dropped;
  }

  async inspect(file: string, caps: BackupCaps, owner: string): Promise<BackupPreview> {
    return await ran(taskpool.execute(inspectTask, this.roots, this.launch, file, caps, owner)) as BackupPreview;
  }

  async commit(owner: string, local: BackupLocal, extra: BackupStep[]): Promise<BackupPending> {
    return await ran(taskpool.execute(commitTask, this.roots, this.launch, owner, local, extra)) as BackupPending;
  }

  async undo(owner: string, local: BackupLocal): Promise<BackupPending> {
    return await ran(taskpool.execute(undoTask, this.roots, this.launch, owner, local)) as BackupPending;
  }

  async undoInfo(): Promise<BackupUndoInfo | undefined> {
    return (await ran(taskpool.execute(undoInfoTask, this.roots, this.launch)) as BackupUndoInfo | null) ?? undefined;
  }

  async recover(): Promise<BackupPending> {
    return await ran(taskpool.execute(recoverTask, this.roots, this.launch)) as BackupPending;
  }

  // the keyboard's: it tells no launch, and waits two seconds at most
  static async recoverAsKeyboard(roots: BackupRoots): Promise<BackupPending> {
    return await ran(taskpool.execute(recoverTask, roots, null)) as BackupPending;
  }

  static async dropUndoAsKeyboard(roots: BackupRoots): Promise<void> {
    await ran(taskpool.execute(dropUndoTask, roots));
  }

  async abandon(): Promise<BackupPending> {
    return await ran(taskpool.execute(abandonTask, this.roots, this.launch)) as BackupPending;
  }

  async begins(turn: string, step: string): Promise<boolean> {
    return await ran(taskpool.execute(beginsTask, this.roots, this.launch, turn, step)) as boolean;
  }

  async done(turn: string, step: string): Promise<BackupPending> {
    return await ran(taskpool.execute(doneTask, this.roots, this.launch, turn, step)) as BackupPending;
  }

  // the keys of the settings left out with it
  async leaveTheme(owner: string, id: string): Promise<string[]> {
    return await ran(taskpool.execute(leaveThemeTask, this.roots, this.launch, owner, id)) as string[];
  }

  async tell(what: string, name: string = '', arg: string = ''): Promise<void> {
    await ran(taskpool.execute(tellTask, this.roots, this.launch, what, name, arg));
  }
}
