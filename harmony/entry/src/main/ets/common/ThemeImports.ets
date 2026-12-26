// The app's side of 主题: a file opened, checked by the system's decoders and placed by youmo-themes, off the UI thread.
import { taskpool } from '@kit.ArkTS';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  deleteTheme, exportTheme, giveUpTheme, listThemes, placeTheme, sweepThemes, ThemeLayoutMade, ThemeLayouts, ThemeOpened, ThemePacks
} from 'libyoumo_ohos.so';
import { leftNow, opened, themeReads } from './ThemeCodec';
import { inTurn } from './Turns';

@Concurrent
function openTask(path: string, name: string, themes: string, layouts: ThemeLayouts, left: SharedArrayBuffer): ThemeOpened {
  return opened(path, name, themes, false, layouts, left);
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

// One page's imports: once it is left, the one running ends and none begins, whatever another page opens.
export class ThemeImport {
  // told to the task's thread: a task cancelled would lose what it had unpacked
  private readonly left: SharedArrayBuffer = new SharedArrayBuffer(4);

  // [dir] of what it returns: to be placed or given up
  open(path: string, name: string, themes: string, layouts: ThemeLayouts): Promise<ThemeOpened> {
    return inTurn(async () => {
      await sweptFirst(themes);
      if (this.gone()) {
        throw new Error('let go');
      }
      const o = await ran(taskpool.execute(openTask, path, name, themes, layouts, this.left)) as ThemeOpened;
      if (this.gone()) {
        await ran(taskpool.execute(giveUpTask, themes, o.dir));
        throw new Error('let go');
      }
      return o;
    });
  }

  letGo(): void {
    Atomics.store(new Int32Array(this.left), 0, 1);
  }

  gone(): boolean {
    return leftNow(this.left);
  }
}

export class ThemeTasks {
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
