// The app's side of the text pack: one import at a time in the process, whichever page or window shows it.
import { hilog } from '@kit.PerformanceAnalysisKit';
import { PackImported } from 'libyoumo_ohos.so';

export const PART_NAME = 'text.youmopack.part';
const PROGRESS_MS = 200;

// libyoumo_ohos's PackImport
export interface PackRun {
  run(fd: number, dir: string, free: number, own: number): Promise<PackImported>;
  progress(): number;
  cancel(): void;
}

@ObservedV2
export class PackImports {
  @Trace running: boolean = false;
  @Trace progress: number = 0;
  // the last import's end, for the user
  @Trace said: string = '';
  // imports and deletions done: what was asked of the last pack is asked again
  @Trace packs: number = 0;
  private now: PackRun | undefined = undefined;

  // the import has a descriptor of its own: one that fails to close must not end the wait for it
  private static closed(close: () => void): void {
    try {
      close();
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'import: %{public}s', (e as Error).message);
    }
  }

  // [file] is closed as soon as the import has its own descriptor; [own]: the version of the app's own pack, 0 for none;
  // false while another runs
  async start(run: PackRun, file: number, close: () => void, dir: string, free: number, own: number): Promise<boolean> {
    if (this.running) {
      PackImports.closed(close);
      return false;
    }
    this.running = true;
    this.progress = 0;
    this.said = '';
    this.now = run;
    const timer = setInterval(() => {
      this.progress = run.progress();
    }, PROGRESS_MS);
    try {
      let importing: Promise<PackImported>;
      try {
        importing = run.run(file, dir, free, own);
      } finally {
        PackImports.closed(close);
      }
      const made = await importing;
      if (made.outcome === 'imported') {
        this.packs++;
      }
      this.said = made.outcome === 'imported' ? (made.newer > 0 ? `文字包：已用 v${made.version} 替换了更新的 v${made.newer}` :
        `已导入文字包 v${made.version}`) : made.outcome === 'cancelled' ? '已取消，原来的文字包没动' : `导入失败：${made.said}`;
    } catch (e) {
      this.said = `导入失败：${(e as Error).message}`;
    } finally {
      clearInterval(timer);
      this.now = undefined;
      this.running = false;
    }
    return true;
  }

  cancel(): void {
    this.now?.cancel();
  }

  // an older one not taken, as asked
  kept(there: number, picked: number): void {
    this.said = `文字包：保留了更新的 v${there}，没有导入 v${picked}`;
  }

  // what an import killed with the app left
  dropPartial(remove: (name: string) => void): void {
    if (!this.running) {
      remove(PART_NAME);
    }
  }

  // [own] as [start]'s; false while an import runs, which would put a pack there again
  delete(remove: () => void, own: number): boolean {
    if (this.running) {
      return false;
    }
    remove();
    this.packs++;
    // the keyboard has the old file open until its next field
    this.said = own > 0 ? `已删除导入的文字包，用回自带的 v${own}；空间过一会儿才腾出来` : '已删除文字包，空间过一会儿才腾出来';
    return true;
  }
}

// the process's one. Not a static of the class: made before @ObservedV2 is applied, it would not be observed
export const APP_IMPORTS: PackImports = new PackImports();
