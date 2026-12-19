// When the keyboard opens an engine on the text pack and what it shows while it has none, apart from Typing.ets so it
// loads where the engine's library does not (unit tests).
import { PackState } from 'libyoumo_ohos.so';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { lookForPack, OpenPack, PackDoors, PackFound, PackGate, PackLook, PackWatch } from '../common/Packs';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const UNREAD = '文字包还读不到，先只能打字母';
// a file that never reads is replaced by an import
const STILL_UNREAD = `${UNREAD}；解锁后老这样就重新导入`;
const UNREAD_FIELDS = 3;
// no data group, or so the system says, and no pack in the HAP
const NO_GROUP_PACK = '文字包还用不了，先只能打字母；一直这样请从应用市场重新安装';
const NOT_OPENED = '文字包没打开，先只能打字母；老这样就重新导入';
// engines in a row opened for a learning directory that was free and did not give it: what they learned in memory goes
// with each, so it ends there
const KEEP_TRIES = 3;
// while another engine is still closing on it: what is learned meanwhile is lost, so the wait is short; not for ever
const KEEP_MS = 200;
const KEEP_LOOKS = 150;

// of libyoumo_ohos.so's Engine
export interface SessionEngine {
  // what it learns is written
  keeps(): boolean;
  // the learning directory it opened without can be written now
  userDirReady(): boolean;
}

export interface SessionHost {
  readonly packs: PackDoors;
  engine: () => SessionEngine | undefined;
  // the data directory looked for, which only an asynchronous call does
  find: () => Promise<void>;
  // the engine opened, if there is a field for it
  openInField: () => void;
  // nothing is being typed, which a close would drop
  idle: () => boolean;
  later: (f: () => void, ms: number) => void;
  check: (pack: OpenPack) => PackState;
  readSettings: () => void;
  // an engine on [pack], given the settings as last read; false: it did not open
  open: (pack: OpenPack) => boolean;
  close: () => void;
  // no engine is on the learning directory
  learningFree: () => boolean;
  show: (status: string, gate: PackGate | undefined) => void;
}

/** What 清掉最近 says with no engine: the lock only where the pack does not read yet ([unreadable]); else the session's
 * own why ([status]: no pack, one that did not open); else that it cannot for now. */
export function noEngineSaid(unreadable: boolean, status: string): string {
  return unreadable ? '现在还做不了：先解锁手机' : status.length > 0 ? status : '现在还做不了';
}

export class PackSession {
  private readonly host: SessionHost;
  private readonly watch: PackWatch = new PackWatch();
  private status: string = '';
  private finding: boolean = false;
  // a good pack did not open in this field: not tried again at each key
  private failed: boolean = false;
  private keepTries: number = 0;
  // fields in a row the pack did not read in
  private unread: number = 0;

  constructor(host: SessionHost) {
    this.host = host;
  }

  /** The pack is there but does not read yet, as before the first unlock. */
  unreadable(): boolean {
    return this.status === UNREAD || this.status === STILL_UNREAD;
  }

  // a field started: an engine is closed that has another pack than the one there, or could keep what it learns
  start(): void {
    this.failed = false;
    this.unread = this.unreadable() ? this.unread + 1 : 0;
    this.look();
    const engine = this.host.engine();
    if (engine !== undefined && this.couldKeep(engine)) {
      this.host.close();
    }
  }

  // a pack imported, replaced or deleted since the last look
  look(): void {
    try {
      const packs = this.host.packs;
      let look = lookForPack(packs);
      if (look.found === PackFound.NONE && !packs.shared() && packs.regroup()) {
        look = lookForPack(packs);
      }
      look.pack?.close();
      if (this.watch.changed(look, packs.shared())) {
        this.failed = false;
        this.keepTries = 0;
        this.host.close();
      }
      if (look.found !== PackFound.LATER && !this.failed) {
        this.status = '';
      }
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'pack: %{public}s', (e as Error).message);
    }
    this.show();
  }

  // an engine opened where there is none; [settingsRead]: the settings were, just now. Whatever throws on the way, the key
  // that asked for it is typed
  open(settingsRead: boolean): void {
    if (this.host.engine() !== undefined || this.failed) {
      return;
    }
    try {
      this.tryOpen(settingsRead);
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'engine not opened: %{public}s', (e as Error).message);
      this.failed = this.host.engine() === undefined;
      this.status = this.failed ? NOT_OPENED : '';
    }
    this.show();
  }

  private tryOpen(settingsRead: boolean): void {
    const packs = this.host.packs;
    const look: PackLook = lookForPack(packs);
    if (look.pack !== undefined) {
      try {
        this.status = this.openOn(look.pack, settingsRead);
      } finally {
        look.pack.close();
      }
    } else if (look.found === PackFound.NONE) {
      this.watch.changed(look, packs.shared());
      this.status = packs.shared() ? '' : NO_GROUP_PACK;
    } else if (!packs.ready()) {
      this.find();
    } else {
      hilog.warn(DOMAIN, TAG, 'pack: %{public}s', look.why);
      this.status = this.unreadSaid();
    }
  }

  private unreadSaid(): string {
    return this.unread >= UNREAD_FIELDS ? STILL_UNREAD : UNREAD;
  }

  // the status to show
  private openOn(pack: OpenPack, settingsRead: boolean): string {
    // the HAP's is the build's own
    if (pack.path.length > 0) {
      const state = this.host.check(pack);
      if (state.gate.length > 0) {
        hilog.error(DOMAIN, TAG, 'pack: %{public}s: %{public}s', state.gate, state.said);
        const gate = PackGate.refused(state.gate, state.version);
        this.watch.tried(pack, gate);
        return gate === undefined ? this.unreadSaid() : '';
      }
    }
    // those read before the first unlock are the defaults
    if (!settingsRead) {
      try {
        this.host.readSettings();
      } catch (e) {
        // opened with those last read, or the defaults, which do not learn
        hilog.error(DOMAIN, TAG, 'settings: %{public}s', (e as Error).message);
      }
    }
    this.failed = !this.host.open(pack);
    this.watch.tried(pack, undefined);
    if (this.failed) {
      return NOT_OPENED;
    }
    const engine = this.host.engine();
    if (engine?.keeps()) {
      this.keepTries = 0;
    } else if (engine !== undefined && !this.host.learningFree()) {
      this.keepSoon(engine, KEEP_LOOKS);
    }
    return '';
  }

  // [engine] closed and another opened, in the same field, once the learning directory is free
  private keepSoon(engine: SessionEngine, looks: number): void {
    this.host.later(() => {
      if (this.host.engine() !== engine) {
        return;
      }
      if (this.host.idle() && this.couldKeep(engine)) {
        this.host.close();
        this.host.openInField();
      } else if (looks > 1) {
        this.keepSoon(engine, looks - 1);
      }
    }, KEEP_MS);
  }

  private find(): void {
    if (this.finding) {
      return;
    }
    this.finding = true;
    let found: Promise<void>;
    try {
      found = this.host.find();
    } catch (e) {
      found = Promise.reject(e as Error);
    }
    found.catch((e: Error) => hilog.warn(DOMAIN, TAG, 'data: %{public}s', e.message)).finally(() => {
      this.finding = false;
      if (!this.host.packs.ready()) {
        this.status = this.unreadSaid();
        this.show();
      } else if (this.host.engine() === undefined) {
        this.look();
        this.host.openInField();
      }
    });
  }

  private couldKeep(engine: SessionEngine): boolean {
    try {
      if (engine.userDirReady()) {
        return true;
      }
      if (engine.keeps() || this.keepTries >= KEEP_TRIES || !this.host.learningFree()) {
        return false;
      }
      this.keepTries++;
      return true;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'user dir: %{public}s', (e as Error).message);
      return false;
    }
  }

  private show(): void {
    this.host.show(this.status, this.watch.gate);
  }
}
