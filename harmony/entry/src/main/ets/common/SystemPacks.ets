// The text packs as this build has them: its own in the module `textpack`, installed with the app and mapped where it lies by
// both processes; an imported one in the data group. A debug build may be without the first, and without the group the
// keyboard would not see an import.
import { common } from '@kit.AbilityKit';
import { fileIo as fs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { Opener, packDamaged, PacksSwept, PackState, packState, packStateWithin, sweepPacks } from 'libyoumo_ohos.so';
import { OpenPack, PACK_NAME, PackDoors, PackFound, PackLook, packToUse, PackTries } from './Packs';
import { SettingsStore } from './Settings';

const MODULE = 'textpack';
const UNOPENED = 'text.youmopack.unopened';

export class SystemPacks implements PackDoors {
  // an update of the app ends its processes: the app's own pack stays the one it was, open as long as the process lives
  private static own: OpenPack | undefined = undefined;
  // what the own pack's descriptor came from: kept, as nothing says it outlives it
  private static module: common.Context | undefined = undefined;
  private static unlocked: boolean = false;
  private static readonly tries: PackTries = new PackTries();
  private static ownState: PackState | undefined = undefined;
  // the imported pack last checked, by its stamp: looked at at each field
  private static checked: string = '';
  private static state: PackState | undefined = undefined;
  private readonly store: SettingsStore;
  private readonly context: common.Context;

  constructor(store: SettingsStore, context: common.Context) {
    this.store = store;
    this.context = context;
  }

  ready(): boolean {
    return this.store.dataReady && !this.store.astray;
  }

  shared(): boolean {
    return this.store.shared;
  }

  regroup(): boolean {
    return this.store.regroup();
  }

  openShared(): OpenPack {
    const path = this.store.dataFiles.path(PACK_NAME);
    const file = fs.openSync(path, fs.OpenMode.READ_ONLY);
    try {
      const s = fs.statSync(file.fd);
      return new OpenPack(file.fd, 0, s.size, `${s.ino}:${s.size}:${s.mtimeNs ?? s.mtime}`, path, () => fs.closeSync(file));
    } catch (e) {
      fs.closeSync(file);
      throw e as Error;
    }
  }

  openOwn(): OpenPack {
    if (SystemPacks.own === undefined) {
      // the asynchronous one that replaces it (API 12) would leave the first field without a pack
      SystemPacks.module = this.context.createModuleContext(MODULE);
      const raw = SystemPacks.module.resourceManager.getRawFdSync(PACK_NAME);
      SystemPacks.own = new OpenPack(raw.fd, raw.offset, raw.length, 'own', '', () => {});
    }
    return SystemPacks.own;
  }

  checkOwn(pack: OpenPack): PackState {
    if (SystemPacks.ownState === undefined || SystemPacks.ownState.gate.length > 0) {
      const state = packStateWithin(pack.fd, pack.offset, pack.length);
      if (state.gate.length > 0) {
        hilog.error(0x5970, 'youmo', 'the app\'s own pack: %{public}s: %{public}s', state.gate, state.said);
      }
      SystemPacks.ownState = state;
    }
    return SystemPacks.ownState;
  }

  check(pack: OpenPack, own: number): PackState {
    // found damaged since (verifyPacks), by the app perhaps, and this the keyboard
    const key = `${own}/${pack.stamp}/${packDamaged(pack.path)}`;
    if (SystemPacks.state === undefined || SystemPacks.checked !== key || SystemPacks.state.gate === 'later') {
      SystemPacks.state = packState(pack.path, own);
      SystemPacks.checked = key;
    }
    return SystemPacks.state;
  }

  sweep(own: number): Promise<PacksSwept> {
    return sweepPacks(this.store.dataFiles.path('.'), own);
  }

  note(stamp: string): void {
    const files = this.store.dataFiles;
    if (stamp.length > 0) {
      files.write(UNOPENED, stamp);
    } else if (files.list().includes(UNOPENED)) {
      files.remove(UNOPENED);
    }
  }

  // [note]'s; a stamp of an earlier pack is no pack's now
  noted(): string {
    try {
      return this.store.dataReady ? this.store.dataFiles.read(UNOPENED) : '';
    } catch (e) {
      // none, as a rule
      return '';
    }
  }

  // asked at each field with nothing imported; a directory once open stays so for the process
  probe(): void {
    if (!SystemPacks.unlocked) {
      this.store.dataFiles.probe();
      SystemPacks.unlocked = true;
    }
  }

  // [packToUse], with an engine opened to see
  toUse(): PackLook {
    return packToUse(this, this.noted(), SystemPacks.tries, (pack: OpenPack) => {
      const engine = new Opener().within(pack.fd, pack.offset, pack.length, [], undefined, 0);
      try {
        engine?.close(0);
      } catch (e) {
        // it did open
        hilog.warn(0x5970, 'youmo', 'pack: %{public}s', (e as Error).message);
      }
      return engine !== null;
    });
  }
}

// the pack for one use of the app's
export function withPack<T>(store: SettingsStore, context: common.Context, use: (pack: OpenPack) => T): T {
  const look = new SystemPacks(store, context).toUse();
  if (look.pack === undefined) {
    throw new Error(look.found === PackFound.NONE ? '还没有文字包，先到首页导入' : '文字包现在读不了，稍后再试');
  }
  try {
    return use(look.pack);
  } finally {
    look.pack.close();
  }
}
