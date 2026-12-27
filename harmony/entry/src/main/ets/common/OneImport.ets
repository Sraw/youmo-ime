// What the text pack's import and the voice pack's share: one at a time in the process, whichever page or window shows it.
import { hilog } from '@kit.PerformanceAnalysisKit';

const PROGRESS_MS = 200;

/** What a page watches of an import while it runs. */
export interface ImportRun {
  progress(): number;
  cancel(): void;
}

/** An import's end: what to say of it, and whether a pack was put there. */
export interface ImportEnd {
  said: string;
  imported: boolean;
}

@ObservedV2
export class OneImport {
  @Trace running: boolean = false;
  @Trace progress: number = 0;
  // the last import's end, for the user
  @Trace said: string = '';
  // imports and deletions done: what was asked of the last pack is asked again
  @Trace packs: number = 0;
  private now: ImportRun | undefined = undefined;

  // the import has a descriptor of its own: one that fails to close must not end the wait for it
  private static closed(close: () => void): void {
    try {
      close();
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'import: %{public}s', (e as Error).message);
    }
  }

  // [begin]: the import; the picked file is closed ([close]) as soon as that has its own descriptor. False while another runs
  protected async only(run: ImportRun, close: () => void, begin: () => Promise<ImportEnd>): Promise<boolean> {
    if (this.running) {
      OneImport.closed(close);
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
      let importing: Promise<ImportEnd>;
      try {
        importing = begin();
      } finally {
        OneImport.closed(close);
      }
      const end = await importing;
      // in one go with [running]: a page asked again by [packs] looks at that too
      if (end.imported) {
        this.packs++;
      }
      this.said = end.said;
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

  // false while an import runs, which would put a pack there again
  protected deleted(remove: () => void, said: string): boolean {
    if (this.running) {
      return false;
    }
    remove();
    this.packs++;
    this.said = said;
    return true;
  }
}
