// The app's side of 主题: a file opened, checked by the system's decoders and placed by youmo-themes, off the UI thread.
import { taskpool } from '@kit.ArkTS';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  deleteTheme, exportTheme, giveUpTheme, listThemes, placeTheme, sweepThemes, ThemeLayoutMade, ThemeLayouts, ThemeOpened, ThemePacks
} from 'libyoumo_ohos.so';
import { opened, themeReads } from './ThemeCodec';
import { inTurn } from './Turns';

@Concurrent
function openTask(path: string, name: string, themes: string, layouts: ThemeLayouts): ThemeOpened {
  const o = opened(path, name, themes, false, layouts);
  // let go as it was done: no one is told of it
  if (taskpool.Task.isCanceled()) {
    giveUpTheme(themes, o.dir);
  }
  return o;
}

@Concurrent
function placeTask(dir: string, themes: string, list: boolean, layouts: ThemeLayouts): ThemeLayoutMade[] {
  return placeTheme(dir, themes, undefined, list, layouts);
}

@Concurrent
function giveUpTask(themes: string, dir: string): void {
  giveUpTheme(themes, dir);
}

@Concurrent
function sweepTask(themes: string): void {
  sweepThemes(themes);
}

@Concurrent
function listTask(themes: string): ThemePacks {
  return listThemes(themes);
}

@Concurrent
function deleteTask(themes: string, id: string): void {
  deleteTheme(themes, id);
}

@Concurrent
function exportTask(dir: string, out: string): void {
  exportTheme(dir, out);
}

// what an unpacking killed midway left goes first; each pack under its own id, which is a built-in's name
@Concurrent
function builtInsTask(files: string[], ids: string[], themes: string): void {
  sweepThemes(themes);
  files.forEach((f: string, i: number) => {
    const o = opened(f, 'built-in.theme', themes, true, { texts: {}, made: {} });
    try {
      placeTheme(o.dir, themes, ids[i], false, { texts: {}, made: {} });
    } catch (e) {
      giveUpTheme(themes, o.dir);
      throw e as Error;
    }
  });
}

@Concurrent
function readsTask(dir: string): boolean {
  return themeReads(dir);
}

// a task's error comes back with its class before the message
async function ran(task: Promise<Object>): Promise<Object> {
  try {
    return await task;
  } catch (e) {
    throw new Error((e as Error).message.replace(/^(\w*Error: )+/, ''));
  }
}

// the themes' directories swept in this process: an import open now is in one too, so no later sweep
const swept: Set<string> = new Set();

async function sweptFirst(themes: string): Promise<void> {
  if (swept.has(themes)) {
    return;
  }
  try {
    await ran(taskpool.execute(sweepTask, themes));
    swept.add(themes);
  } catch (e) {
    // a theme not put back is tried again by the next change, which then fails with it
    hilog.warn(0x5970, 'youmo', 'themes sweep: %{public}s', (e as Error).message);
  }
}

// the built-in packs' unpacking, from the theme page and a backup's at once
let builtInLast: Promise<void> = Promise.resolve();

export class ThemeTasks {
  private static opening: taskpool.Task | undefined = undefined;

  // [dir] of what it returns: to be placed or given up
  static open(path: string, name: string, themes: string, layouts: ThemeLayouts): Promise<ThemeOpened> {
    const task = new taskpool.Task(openTask, path, name, themes, layouts);
    ThemeTasks.opening = task;
    return inTurn(async () => {
      try {
        await sweptFirst(themes);
        if (ThemeTasks.opening !== task) {
          throw new Error('let go');
        }
        const o = await ran(taskpool.execute(task)) as ThemeOpened;
        // let go as it ended
        if (ThemeTasks.opening !== task) {
          await ran(taskpool.execute(giveUpTask, themes, o.dir));
          throw new Error('let go');
        }
        return o;
      } finally {
        if (ThemeTasks.opening === task) {
          ThemeTasks.opening = undefined;
        }
      }
    });
  }

  // the theme being opened is no longer wanted: its conversion ends, [open] fails
  static letGo(): void {
    const task = ThemeTasks.opening;
    ThemeTasks.opening = undefined;
    if (task !== undefined) {
      try {
        taskpool.cancel(task);
      } catch (e) {
        // not begun, or ended
        hilog.info(0x5970, 'youmo', 'theme open let go: %{public}s', (e as Error).message);
      }
    }
  }

  static place(dir: string, themes: string, list: boolean, layouts: ThemeLayouts): Promise<ThemeLayoutMade[]> {
    return inTurn(async () => await ran(taskpool.execute(placeTask, dir, themes, list, layouts)) as ThemeLayoutMade[]);
  }

  static giveUp(themes: string, dir: string): Promise<void> {
    return inTurn(async () => {
      await ran(taskpool.execute(giveUpTask, themes, dir));
    });
  }

  // the first of the process sweeps what a killed import left
  static list(themes: string): Promise<ThemePacks> {
    return inTurn(async () => {
      await sweptFirst(themes);
      return await ran(taskpool.execute(listTask, themes)) as ThemePacks;
    });
  }

  // within a restore's turn: no sweep
  static listNow(themes: string): Promise<ThemePacks> {
    return ran(taskpool.execute(listTask, themes)) as Promise<ThemePacks>;
  }

  static remove(themes: string, id: string): Promise<void> {
    return inTurn(async () => {
      await sweptFirst(themes);
      await ran(taskpool.execute(deleteTask, themes, id));
    });
  }

  static async export(dir: string, out: string): Promise<void> {
    await ran(taskpool.execute(exportTask, dir, out));
  }

  static builtIns(files: string[], ids: string[], themes: string): Promise<void> {
    const turn = builtInLast.then(async () => {
      await ran(taskpool.execute(builtInsTask, files, ids, themes));
    });
    builtInLast = turn.then(() => {}, () => {});
    return turn;
  }

  static async reads(dir: string): Promise<boolean> {
    return await ran(taskpool.execute(readsTask, dir)) as boolean;
  }
}
