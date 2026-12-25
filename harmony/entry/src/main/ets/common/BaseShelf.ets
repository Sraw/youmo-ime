// The base dictionaries' changes on libyoumo_ohos.so, one after another, compiled after each (BaseDictionaries.ets).
import { common } from '@kit.AbilityKit';
import { fileIo } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  BaseDictionary, baseDictionaries, BaseMade, baseOwed, BasePicked, deleteBase, importBase, makeBase, prepareBase, turnBase
} from 'libyoumo_ohos.so';
import { BASE_DIR, BASE_MADE, Listed, NotCompiled, PickedForBase, wholeImport } from './BaseDictionaries';
import { OpenPack } from './Packs';
import { SettingsStore, Writer } from './Settings';
import { withPack } from './SystemPacks';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// how a picked file read into the cache begins, to be swept where the app ended before its question was answered
export const BASE_TEMP = 'base-';

function said(p: BasePicked): PickedForBase {
  return {
    outcome: p.outcome, reason: p.reason, message: p.message, rime: p.rime, words: p.words, guessed: p.guessed,
    unguessed: p.unguessed, unread: p.unread
  };
}

// the page's changes one after another, as Android's DictionaryChanges, also across pages
let queue: Promise<void> = Promise.resolve();

function inTurn<T>(work: () => Promise<T>): Promise<T> {
  const done = queue.then(work);
  queue = done.then(() => {}, () => {});
  return done;
}

export class BaseShelf {
  // a page opened then waits for its list
  static compiling: boolean = false;
  private readonly context: common.Context;
  private readonly store: SettingsStore;

  constructor(context: common.Context, store: SettingsStore = SettingsStore.of(context, Writer.APP)) {
    this.context = context;
    this.store = store;
  }

  // the dictionaries' directory; undefined until the data directory is found
  dir(): string | undefined {
    return this.store.dataReady ? `${this.store.dataFiles.path('host')}/${BASE_DIR}` : undefined;
  }

  private where(): string {
    const dir = this.dir();
    if (dir === undefined) {
      throw new Error('没能读出设置，稍后再试');
    }
    return dir;
  }

  private pack<T>(use: (pack: OpenPack) => T): T {
    return withPack(this.store, this.context, use);
  }

  list(): Promise<Listed[]> {
    return inTurn(() => baseDictionaries(this.where())).then((l: BaseDictionary[]) => l.map((d: BaseDictionary): Listed => {
      return { name: d.name, on: d.on, words: d.words, missing: d.missing };
    }));
  }

  // the picked file in fd read for the base into the cache; its lines' path with what was found
  prepare(fd: number, name: string): Promise<[string, PickedForBase]> {
    const out = `${this.context.cacheDir}/${BASE_TEMP}${Date.now()}.txt`;
    return this.pack<Promise<BasePicked>>((p: OpenPack) => prepareBase(fd, name, out, p.fd, p.offset, p.length))
      .then((found: BasePicked): [string, PickedForBase] => {
        if (found.outcome !== 'words') {
          this.drop(out);
        }
        return [out, said(found)];
      });
  }

  // prepare's lines kept and compiled in; refused: as prepare says
  import(lines: string, name: string, words: number): Promise<PickedForBase> {
    return inTurn(async () => {
      try {
        const dir = this.where();
        return await wholeImport(async () => said(await importBase(dir, lines, name, words)), () => this.compile(),
          () => deleteBase(dir, name));
      } finally {
        this.drop(lines);
      }
    });
  }

  turn(name: string, on: boolean): Promise<PickedForBase> {
    return inTurn(async () => {
      const turned = await turnBase(this.where(), name, on);
      if (turned.outcome === 'words') {
        await this.compiled();
      }
      return said(turned);
    });
  }

  delete(name: string): Promise<boolean> {
    return inTurn(async () => {
      const gone = await deleteBase(this.where(), name);
      await this.compiled();
      return gone;
    });
  }

  // compiled where the sources changed or the text pack did (an app update), as Android's page does when it opens;
  // unasked, not what failed or ended the app twice before. In one turn: asked twice at once, the second sees what the
  // first came to and does not repeat it. [starts] as it compiles; whether it did
  updateOwed(unasked: boolean, starts: () => void = () => {}): Promise<boolean> {
    return inTurn(async () => {
      if (!await this.compileOwed(unasked)) {
        // a file damaged in place, as long as it was, only shows as it is opened whole: the page's to do, as the iPhone's
        const mended = !unasked && (await this.make()).made;
        if (mended) {
          await this.store.put(BASE_MADE, Date.now());
        }
        return mended;
      }
      starts();
      await this.compile();
      return true;
    });
  }

  private compileOwed(unasked: boolean): Promise<boolean> {
    const dir = this.where();
    return this.pack<Promise<boolean>>((p: OpenPack) => baseOwed(dir, p.fd, p.offset, p.length, this.store.read().methods, unasked));
  }

  // after a change that is on the disk whether or not this ends well
  private compiled(): Promise<BaseMade> {
    return this.compile().catch((e: Error): BaseMade => {
      throw new NotCompiled(e.message);
    });
  }

  private make(): Promise<BaseMade> {
    const dir = this.where();
    return this.pack<Promise<BaseMade>>((p: OpenPack) => makeBase(dir, p.fd, p.offset, p.length, this.store.read().methods));
  }

  private async compile(): Promise<BaseMade> {
    BaseShelf.compiling = true;
    try {
      const made = await this.make();
      await this.store.put(BASE_MADE, Date.now());
      return made;
    } finally {
      BaseShelf.compiling = false;
    }
  }

  // the cache's copy, which can be as large as the file
  drop(path: string): void {
    try {
      if (fileIo.accessSync(path)) {
        fileIo.unlinkSync(path);
      }
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'base lines: %{public}s', (e as Error).message);
    }
  }
}
