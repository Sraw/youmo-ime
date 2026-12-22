// Where a backup finds the data group's files, and what a restore left there.
import { fileIo as fs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { BackupRoot, BackupRoots, LearningHold } from 'libyoumo_ohos.so';
import { BackupTasks } from './BackupTasks';
import { THEMES_DIR } from './DrawnTheme';
import { LAYOUTS_DIR } from './Layouts';

export const ENGINE_DIR = 'engine';
export const CLIPBOARD_DIR = 'clipboard';
export const RESTORE_DIR = '.youmo-restore';
export const UNDO_DIR = '.youmo-undo';
export const KEPT_DIR = '.youmo-kept';
// the crate's Stage::ALL: past its steps too, one is not over
const COMMITTED: string[] = ['COMMITTED.json', 'DONE.json', 'ROLLBACK.json', 'ROLLED_BACK.json'];

// the crate's Token, a restore's directory here. What a restore over leaves goes under another name (disk.rs's
// `.youmo-gone-`) with its DONE.json in it, and a thread deletes it after the call that ended the restore is back
const TOKEN = /^[a-z0-9_-]{1,64}$/;

export function rootsOf(group: string): BackupRoots {
  const root = (name: string): BackupRoot => {
    return { path: `${group}/${name}`, volume: 0 };
  };
  return {
    engine: root(ENGINE_DIR), hostData: root('host'), hostConfig: root('config'), themes: root(THEMES_DIR), layouts: root(LAYOUTS_DIR),
    extra: [{ prefix: CLIPBOARD_DIR, root: root(CLIPBOARD_DIR) }],
    volumes: [group]
  };
}

export function listed(dir: string): string[] {
  try {
    return fs.listFileSync(dir);
  } catch (e) {
    return [];
  }
}

// a restore or an undo committed and not over
export function committed(group: string): boolean {
  const dir = `${group}/${RESTORE_DIR}`;
  return listed(dir).filter((name: string) => TOKEN.test(name))
    .some((token: string) => listed(`${dir}/${token}`).some((n: string) => COMMITTED.includes(n)));
}

// anything of a restore's there, to be gone on with or swept
export function anyLeft(group: string): boolean {
  return [RESTORE_DIR, UNDO_DIR].some((d: string) => fs.accessSync(`${group}/${d}`));
}

// as the keyboard's process starts: the files of a restore whose app died are put in place and an undo past its days deleted.
// The settings are the app's alone to write, at its next start
export async function recoverAtOpen(dir: string): Promise<void> {
  const group = dir.replace(/\/$/, '');
  if (!anyLeft(group)) {
    return;
  }
  const hold = committed(group) ? new LearningHold(`${group}/${ENGINE_DIR}`) : undefined;
  if (hold !== undefined && !hold.held) {
    return;
  }
  try {
    await BackupTasks.recoverAsKeyboard(rootsOf(group));
  } catch (e) {
    hilog.error(0x5970, 'youmo', 'restore: %{public}s', (e as Error).message);
  } finally {
    hold?.release();
  }
}

/**
 * 清掉最近 from the keyboard, as Restores.dropUndo: no undo brings the cleared back. True where the old files restores
 * left may still hold it.
 */
export async function dropUndoAtKeyboard(dir: string): Promise<boolean> {
  const group = dir.replace(/\/$/, '');
  if (!anyLeft(group)) {
    return false;
  }
  await BackupTasks.dropUndoAsKeyboard(rootsOf(group));
  return listed(`${group}/${KEPT_DIR}`).length > 0;
}
