// Which text pack is used: the app's own, or one imported into the data group where that is newer. Apart from SystemPacks.ets
// so it loads where the engine's library does not (unit tests).
import { PacksSwept, PackState } from 'libyoumo_ohos.so';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { noFile, unlocked } from './Files';

export const PACK_NAME = 'text.youmopack';

export const SOURCE_URL = 'https://github.com/Sraw/youmo-ime';

/** Where the browser gets a pack: its button, the page. */
export const PACK_PAGES: Map<string, string> = new Map([
  ['GitHub 下载', `${SOURCE_URL}/releases`],
  ['123 云盘下载', 'https://4007097880.share.123pan.cn/123pan/Vmwowh-FpFth?pwd=PUiB#'],
]);

// LATER: it cannot be told yet (before the first unlock, or any error but "no such file")
export enum PackFound { THERE, NONE, LATER }

// a pack open for the engine to take; the engine keeps a descriptor of its own
export class OpenPack {
  readonly fd: number;
  readonly offset: number;
  readonly length: number;
  // another file in its place has another stamp
  readonly stamp: string;
  // empty for the app's own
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
  // of [pack]
  readonly state: PackState | undefined;
  // the version of the app's own pack, 0 for none that works
  readonly own: number;
  // of an imported one not used, the app's own being [pack]
  readonly beside: PackState | undefined;

  constructor(found: PackFound, pack: OpenPack | undefined, why: string, state?: PackState, own: number = 0, beside?: PackState) {
    this.found = found;
    this.pack = pack;
    this.why = why;
    this.state = state;
    this.own = own;
    this.beside = beside;
  }

  imported(): boolean {
    return this.pack !== undefined && this.pack.path.length > 0;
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
  checkOwn(pack: OpenPack): PackState;
  // an imported pack beside the app's [own] version
  check(pack: OpenPack, own: number): PackState;
  // the imported pack deleted if it is of no use beside [own], and what an import killed left: which of them were
  sweep(own: number): Promise<PacksSwept>;
  // the stamp of an imported pack that did not open is kept for both processes; empty: none
  note(stamp: string): void;
  // throws where the group's directory takes no file
  probe(): void;
}

// one whose check throws costs only itself where the app's own works
function checked(doors: PackDoors, imported: OpenPack, own: number): PackState {
  try {
    return doors.check(imported, own);
  } catch (e) {
    if (own === 0) {
      throw e as Error;
    }
    hilog.warn(0x5970, 'youmo', 'the imported pack: %{public}s', (e as Error).message);
    return { gate: 'later', version: 0, size: 0, said: (e as Error).message, standing: 'kept' };
  }
}

// [passed]: the stamp of an imported pack that did not open, for which the app's own is used
export function lookForPack(doors: PackDoors, passed: string = ''): PackLook {
  let own: OpenPack | undefined = undefined;
  let why = '';
  try {
    own = doors.openOwn();
  } catch (e) {
    why = (e as Error).message;
  }
  let imported: OpenPack | undefined = undefined;
  try {
    const state = own === undefined ? undefined : doors.checkOwn(own);
    const version = state !== undefined && state.gate.length === 0 ? state.version : 0;
    if (!doors.ready()) {
      own?.close();
      return new PackLook(PackFound.LATER, undefined, 'the data directory is not found yet', undefined, version);
    }
    let none = true;
    let readable = true;
    if (doors.shared()) {
      try {
        imported = doors.openShared();
      } catch (e) {
        why = (e as Error).message;
        none = noFile(e as Error, () => doors.probe());
        readable = none || unlocked(() => doors.probe());
      }
    }
    if (imported !== undefined) {
      const beside = checked(doors, imported, version);
      if (version === 0 || beside.standing === 'newer' && imported.stamp !== passed) {
        own?.close();
        return new PackLook(PackFound.THERE, imported, '', beside, version);
      }
      imported.close();
      return new PackLook(PackFound.THERE, own, '', state, version, beside);
    }
    // before the first unlock an imported pack, the settings and the learning do not read: letters type until they do
    if (own !== undefined && (version > 0 && readable || none)) {
      return new PackLook(PackFound.THERE, own, '', state, version);
    }
    own?.close();
    return new PackLook(none ? PackFound.NONE : PackFound.LATER, undefined, why, undefined, version);
  } catch (e) {
    own?.close();
    imported?.close();
    throw e as Error;
  }
}

// what a process of the app's found of the imported pack, by its stamp
export class PackTries {
  opened: string = '';
  // for this process alone: it may be for want of memory, and the keyboard typing on the pack
  refused: string = '';
}

/** [lookForPack] for the app, whose uses each open an engine of their own: an imported pack is opened once ([opens]) before
 *  it is used in the app's own one's place. [noted]: the stamp of one the keyboard could not open. */
export function packToUse(doors: PackDoors, noted: string, tries: PackTries, opens: (pack: OpenPack) => boolean): PackLook {
  const look = lookForPack(doors, noted);
  const pack = look.pack;
  if (pack === undefined || !look.imported() || look.own === 0 || pack.stamp === tries.opened) {
    return look;
  }
  if (pack.stamp !== tries.refused) {
    let opened = false;
    try {
      opened = opens(pack);
    } catch (e) {
      hilog.error(0x5970, 'youmo', 'the imported pack did not open: %{public}s', (e as Error).message);
    }
    if (opened) {
      tries.opened = pack.stamp;
      return look;
    }
    tries.refused = pack.stamp;
  }
  pack.close();
  return lookForPack(doors, pack.stamp);
}

/** What the home page says of the pack used, [look.pack] there. */
export function packLine(look: PackLook): string {
  const s = look.state as PackState;
  if (s.gate.length > 0) {
    return PackGate.refused(s.gate, s.version)?.title ?? '文字包现在读不了';
  }
  const size = `${Math.round(s.size / 1e6)} MB`;
  if (look.imported()) {
    return look.own > 0 ? `正在用导入的 v${s.version}（${size}），应用自带 v${look.own}` : `文字包 v${s.version}（${size}）`;
  }
  const own = `随应用自带，v${s.version}（${size}）`;
  switch (look.beside?.standing) {
    case 'newer':
      return `导入的 v${look.beside.version} 打不开，正在用自带的 v${s.version}（${size}），可以删掉导入的`;
    case 'spare':
      return look.beside.gate === 'damaged' ? `${own}。导入的那份已损坏，要用请重新导入` :
        `${own}。以前导入的用不上了，键盘下次打开时自动删掉`;
    case 'kept':
      return look.beside.gate === 'needsNewerApp' ? `${own}。导入的 v${look.beside.version} 是给更新版应用的，先留着` :
        `${own}。导入的那份现在读不了，先留着`;
    default:
      return own;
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
