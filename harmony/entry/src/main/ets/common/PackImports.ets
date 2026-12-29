// The app's side of the text pack: its import (OneImport), and what is said of it.
import { PackImported } from 'libyoumo_ohos.so';
import { ImportEnd, ImportRun, OneImport } from './OneImport';

export const PART_NAME = 'text.youmopack.part';

// libyoumo_ohos's PackImport
export interface PackRun extends ImportRun {
  run(fd: number, dir: string, free: number, own: number): Promise<PackImported>;
}

@ObservedV2
export class PackImports extends OneImport {
  // [own]: the version of the app's own pack, 0 for none
  start(run: PackRun, file: number, close: () => void, dir: string, free: number, own: number): Promise<boolean> {
    return this.only(run, close, async (): Promise<ImportEnd> => {
      const made = await run.run(file, dir, free, own);
      const imported = made.outcome === 'imported';
      const said = imported ? (made.newer > 0 ? `文字包：已用 v${made.version} 替换了更新的 v${made.newer}` :
        `已导入文字包 v${made.version}`) : made.outcome === 'cancelled' ? '已取消，原来的文字包没动' : `导入失败：${made.said}`;
      return { said: said, imported: imported };
    });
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

  // [own] as [start]'s
  delete(remove: () => void, own: number): boolean {
    // the keyboard has the old file open until its next field
    return this.deleted(remove, own > 0 ? `已删除导入的文字包，用回自带的 v${own}；空间过一会儿才腾出来` : '已删除文字包，空间过一会儿才腾出来');
  }
}

// the process's one. Not a static of the class: made before @ObservedV2 is applied, it would not be observed
export const APP_IMPORTS: PackImports = new PackImports();
