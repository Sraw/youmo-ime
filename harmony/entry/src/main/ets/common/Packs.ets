// The text pack where this build has it: in the data group, imported by the app and read by both processes; in the HAP
// for a build without the group, whose keyboard would not see an import.
import { fileIo as fs } from '@kit.CoreFileKit';
import { resourceManager } from '@kit.LocalizationKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { noFile } from './Files';
import { SettingsStore } from './Settings';

export const PACK_NAME = 'text.youmopack';

// LATER: it cannot be told yet (before the first unlock, or any error but "no such file")
export enum PackFound { THERE, NONE, LATER }

// a pack open for the engine to take; the engine keeps a descriptor of its own
export class OpenPack {
  readonly fd: number;
  readonly offset: number;
  readonly length: number;
  // another file in its place has another stamp
  readonly stamp: string;
  // empty for the HAP's
  readonly path: string;
  private readonly done: () => void;

  constructor(fd: number, offset: number, length: number, stamp: string, path: string, done: () => void) {
    this.fd = fd;
    this.offset = offset;
    this.length = length;
    this.stamp = stamp;
    this.path = path;
    this.done = done;
  }

  // one that fails to close must not cost the engine opened (it would hold the learning directory)
  close(): void {
    try {
      this.done();
    } catch (e) {
      hilog.warn(0x5970, 'youmo', 'pack: %{public}s', (e as Error).message);
    }
  }
}

export class PackLook {
  readonly found: PackFound;
  readonly pack: OpenPack | undefined;
  readonly why: string;

  constructor(found: PackFound, pack: OpenPack | undefined, why: string) {
    this.found = found;
    this.pack = pack;
    this.why = why;
  }
}

// what Android's APK holds rather than the text pack (EngineDataPlugin's assets), under the names the engine asks
export const APP_ASSETS = ['engine/emoji.data', 'engine/chaizi.data', 'engine/charinfo.data', 'engine/charlevels.data',
  'engine/opencc-s2tw.data', 'engine/auxcode.data', 'unicode/charselectdata'];

export interface PackDoors {
  // the data directory is found
  ready(): boolean;
  // false: the build has no data group
  shared(): boolean;
  // it was said to have none, and that is not so (any more): the data directory is to be found again
  regroup(): boolean;
  // these throw as @kit.CoreFileKit does
  openShared(): OpenPack;
  openOwn(): OpenPack;
  // throws where the group's directory takes no file
  probe(): void;
}

export function lookForPack(doors: PackDoors): PackLook {
  if (!doors.ready()) {
    return new PackLook(PackFound.LATER, undefined, 'the data directory is not found yet');
  }
  const shared = doors.shared();
  try {
    return new PackLook(PackFound.THERE, shared ? doors.openShared() : doors.openOwn(), '');
  } catch (e) {
    const why = (e as Error).message;
    if (!shared) {
      return new PackLook(PackFound.NONE, undefined, why);
    }
    return new PackLook(noFile(e as Error, () => doors.probe()) ? PackFound.NONE : PackFound.LATER,
      undefined, why);
  }
}

export class SystemPacks implements PackDoors {
  private readonly store: SettingsStore;
  private readonly resources: resourceManager.ResourceManager;

  constructor(store: SettingsStore, resources: resourceManager.ResourceManager) {
    this.store = store;
    this.resources = resources;
  }

  ready(): boolean {
    return this.store.dataReady;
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
    const raw = this.resources.getRawFdSync(PACK_NAME);
    return new OpenPack(raw.fd, raw.offset, raw.length, 'hap', '', () => this.resources.closeRawFdSync(PACK_NAME));
  }

  probe(): void {
    this.store.dataFiles.probe();
  }
}

// the pack for one use of the app's
export function withPack<T>(store: SettingsStore, resources: resourceManager.ResourceManager, use: (pack: OpenPack) => T): T {
  const look = lookForPack(new SystemPacks(store, resources));
  if (look.pack === undefined) {
    throw new Error(look.found === PackFound.NONE ? '还没有文字包，先到首页导入' : '文字包现在读不了，稍后再试');
  }
  try {
    return use(look.pack);
  } finally {
    look.pack.close();
  }
}

// why the keyboard shows a notice instead of its keys, as iOS's KeyboardGate
export class PackGate {
  readonly title: string;
  readonly hint: string;

  constructor(title: string, hint: string) {
    this.title = title;
    this.hint = hint;
  }

  static none(): PackGate {
    return new PackGate('需要导入文字包才能打字', IMPORT_HINT);
  }

  // PackState's gate; undefined for one that is not the pack's fault
  static refused(gate: string, version: number): PackGate | undefined {
    switch (gate) {
      case 'unsigned':
        return PackGate.none();
      case 'needsUpdate':
        return new PackGate(`文字包需要更新到 v${version}`, IMPORT_HINT);
      case 'needsNewerApp':
        return new PackGate(`文字包 v${version} 是给更新版应用的：请更新幽默输入法`, '更新幽默输入法 App 后再打字');
      case 'damaged':
        return new PackGate('文字包已损坏，请重新导入', IMPORT_HINT);
      default:
        return undefined;
    }
  }
}

const IMPORT_HINT = '点这里打开幽默输入法 App，再点「导入文字包」';

// the pack the keyboard's engine has, against the one there now
export class PackWatch {
  private stamp: string = '';
  // of no pack, or of the one with [stamp]
  gate: PackGate | undefined = undefined;

  // at a field's start: whether the engine open is to be closed, its pack gone or another in its place. One that cannot
  // be read for now changes nothing: the engine has its own descriptor
  changed(look: PackLook, shared: boolean): boolean {
    if (look.found === PackFound.LATER) {
      return false;
    }
    if (look.pack === undefined) {
      this.stamp = '';
      // without the group an import would not reach the keyboard: letters type
      this.gate = shared ? PackGate.none() : undefined;
      return true;
    }
    if (look.pack.stamp === this.stamp) {
      return false;
    }
    this.stamp = '';
    this.gate = undefined;
    return true;
  }

  // [pack] tried: refused with [gate], or opened, or not to be opened for now
  tried(pack: OpenPack, gate: PackGate | undefined): void {
    this.stamp = pack.stamp;
    this.gate = gate;
  }
}
