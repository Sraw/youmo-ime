// When the keyboard opens an engine on the text pack and what it shows while it has none, apart from Typing.ets so it
// loads where the engine's library does not (unit tests).
import { PacksSwept } from 'libyoumo_ohos.so';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { lookForPack, OpenPack, PackDoors, PackFound, PackGate, PackLook, PackWatch } from '../common/Packs';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const UNREAD = '文字包还读不到，先只能打字母';
// a file that never reads is replaced by an import
const STILL_UNREAD = `${UNREAD}；解锁后老这样就重新导入`;
// an import would be refused beside the app's own
const OWN_STILL_UNREAD = `${UNREAD}；解锁后老这样就重启手机`;
const UNREAD_FIELDS = 3;
// no data group, or so the system says. Not to install again, which loses the words that are only out of sight
const NO_GROUP = '读不到你的词和设置，先只能打字母；一直这样就重启手机';
const NOT_OPENED = '文字包没打开，先只能打字母；老这样就重新导入';
const OWN_NOT_OPENED = '文字包没打开，先只能打字母；老这样就重启手机，或到应用市场更新';
// engines in a row opened for a learning directory that was free and did not give it: what they learned in memory goes
// with each, so it ends there
const KEEP_TRIES = 3;
// while another engine is still closing on it: what is learned meanwhile is lost, so the wait is short; not for ever
const KEEP_MS = 200;
const KEEP_LOOKS = 150;
// the longest a key waits for the data directory to be found
const HOLD_MS = 2000;
// from the engine's opening to the delete of what an import left of no use: past the first keys
const SPARE_MS = 3000;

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

// what a key pressed before the engine first opens is to find as it was: [before] sets the board and Shift it was
// pressed on, [after] puts back those shown now
export interface HeldOn {
  before: () => void;
  after: () => void;
}

// [key]: it types, so ⌫ takes it back
class Held {
  readonly act: () => void;
  readonly key: boolean;

  constructor(act: () => void, key: boolean) {
    this.act = act;
    this.key = key;
  }
}

export class PackSession {
  private readonly host: SessionHost;
  private readonly watch: PackWatch = new PackWatch();
  private status: string = '';
  private finding: boolean = false;
  // the keys pressed meanwhile, in order; not for ever
  private held: Held[] = [];
  private heldOn: HeldOn | undefined = undefined;
  // each batch of them has a wait of its own
  private batch: number = 0;
  private heldLong: boolean = false;
  // a good pack did not open in this field: not tried again at each key
  private failed: boolean = false;
  private keepTries: number = 0;
  // fields in a row the pack did not read in
  private unread: number = 0;
  // the stamp of an imported pack that did not open, newer than the app's own, which is used instead
  private passed: string = '';
  // the version of the app's own pack at the last look
  private own: number = 0;
  // a sweep is waiting or under way; one was done since the session began
  private sweeping: boolean = false;
  private swept: boolean = false;
  // the app's pages may be told of an imported pack that did not open
  private marked: boolean = true;

  constructor(host: SessionHost) {
    this.host = host;
  }

  /** The pack is there but does not read yet, as before the first unlock. */
  unreadable(): boolean {
    return [UNREAD, STILL_UNREAD, OWN_STILL_UNREAD].includes(this.status);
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
      // asked whatever pack is there: the app's own types without the group, on settings and a learning of no one's
      if (!packs.shared() && packs.regroup()) {
        this.host.close();
      }
      const look = lookForPack(packs, this.passed);
      look.pack?.close();
      this.own = look.own;
      if (this.watch.changed(look, packs.shared())) {
        this.failed = false;
        this.keepTries = 0;
        this.host.close();
      }
      if (look.found !== PackFound.LATER && !this.failed) {
        this.status = '';
      }
      const engine = this.host.engine();
      if (engine !== undefined) {
        this.unmark(look);
        this.sweep(engine, look);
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
      this.status = this.failed ? this.notOpened() : '';
    }
    this.show();
  }

  private tryOpen(settingsRead: boolean): void {
    const packs = this.host.packs;
    const look: PackLook = lookForPack(packs, this.passed);
    this.own = look.own;
    if (look.pack !== undefined) {
      this.status = this.openLook(look, settingsRead);
      if (this.failed && look.imported() && look.own > 0) {
        this.insteadOf(look.pack.stamp);
      }
    } else if (look.found === PackFound.NONE) {
      this.watch.changed(look, packs.shared());
      this.status = packs.shared() ? '' : NO_GROUP;
    } else if (!packs.ready()) {
      this.find();
    } else {
      hilog.warn(DOMAIN, TAG, 'pack: %{public}s', look.why);
      this.status = this.unreadSaid();
    }
  }

  private unreadSaid(): string {
    if (!this.host.packs.shared()) {
      return NO_GROUP;
    }
    return this.unread < UNREAD_FIELDS ? UNREAD : this.own > 0 ? OWN_STILL_UNREAD : STILL_UNREAD;
  }

  private notOpened(): string {
    return this.own > 0 ? OWN_NOT_OPENED : NOT_OPENED;
  }

  // the app's own pack for the imported one of [stamp], which did not open
  private insteadOf(stamp: string): void {
    hilog.error(DOMAIN, TAG, 'the imported pack did not open: the app\'s own instead');
    const look = lookForPack(this.host.packs, stamp);
    if (look.pack === undefined) {
      return;
    }
    this.failed = false;
    this.status = this.openLook(look, true);
    // neither opens: not the imported one's fault, which is tried again at the next field
    this.passed = this.failed ? '' : stamp;
    this.note(this.passed);
  }

  // for the app's pages, which would open it again and say it is in use
  private note(stamp: string): void {
    try {
      this.host.packs.note(stamp);
      this.marked = stamp.length > 0;
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'pack: %{public}s', (e as Error).message);
    }
  }

  // the engine is on the pack of [look]: an imported one opens after all
  private unmark(look: PackLook): void {
    if (this.marked && look.imported() && look.own > 0) {
      this.note('');
    }
  }

  private openLook(look: PackLook, settingsRead: boolean): string {
    const pack = look.pack as OpenPack;
    try {
      return this.openOn(look, pack, settingsRead);
    } finally {
      pack.close();
    }
  }

  // what is of no use beside the app's own pack deleted once [engine] has its pack: an import the own one caught up with, at
  // each field until it is gone, and once whatever an import killed left, or later where one running holds it
  private sweep(engine: SessionEngine, look: PackLook): void {
    if (this.sweeping || look.own === 0 || this.swept && look.beside?.standing !== 'spare') {
      return;
    }
    this.sweeping = true;
    this.sweepSoon(engine, look.own);
  }

  private sweepSoon(engine: SessionEngine, own: number): void {
    this.host.later(() => {
      if (this.host.engine() !== engine) {
        this.sweeping = false;
        return;
      }
      if (!this.host.idle()) {
        this.sweepSoon(engine, own);
        return;
      }
      let swept: Promise<PacksSwept>;
      try {
        swept = this.host.packs.sweep(own);
      } catch (e) {
        swept = Promise.reject(e as Error);
      }
      swept.then((s: PacksSwept) => {
        this.swept = !s.held;
        hilog.info(DOMAIN, TAG, 'an import of no use: %{public}s', s.pack || s.part ? 'deleted' : s.held ? 'held' : 'none');
      }).catch((e: Error) => {
        hilog.warn(DOMAIN, TAG, 'an import of no use is not deleted: %{public}s', e.message);
      }).finally(() => {
        this.sweeping = false;
      });
    }, SPARE_MS);
  }

  // the status to show
  private openOn(look: PackLook, pack: OpenPack, settingsRead: boolean): string {
    const state = look.state;
    if (state !== undefined && state.gate.length > 0) {
      hilog.error(DOMAIN, TAG, 'pack: %{public}s: %{public}s', state.gate, state.said);
      const gate = PackGate.refused(state.gate, state.version);
      this.watch.tried(pack, gate);
      return gate === undefined ? this.unreadSaid() : '';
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
      return this.notOpened();
    }
    this.unmark(look);
    const engine = this.host.engine();
    if (engine !== undefined) {
      this.sweep(engine, look);
    }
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

  /** A key's act while the data directory is looked for: kept for the engine that opens then. False: done as it comes.
   *  One that types nothing ([key] false) is kept only behind one that does. */
  hold(act: () => void, key: boolean = true, on?: HeldOn): boolean {
    if (!this.finding || this.heldLong || (!key && !this.holding())) {
      return false;
    }
    if (this.held.push(new Held(act, key)) === 1) {
      this.heldOn = on;
      const batch = ++this.batch;
      this.host.later(() => {
        if (batch === this.batch) {
          this.heldLong = this.finding;
          this.giveHeld();
        }
      }, HOLD_MS);
    }
    return true;
  }

  holding(): boolean {
    return this.held.length > 0;
  }

  /** ⌫: the last key kept goes, and with none left what is behind them is done. False: none is, and ⌫ is the field's. */
  takeBack(): boolean {
    let last = this.held.length - 1;
    while (last >= 0 && !this.held[last].key) {
      last--;
    }
    if (last < 0) {
      return false;
    }
    this.held.splice(last, 1);
    if (!this.held.some((h: Held) => h.key)) {
      this.giveHeld();
    }
    return true;
  }

  /** Another field: the last one's keys are not typed into it, nor is its wait theirs. */
  dropHeld(): void {
    this.held = [];
    this.heldOn = undefined;
    this.heldLong = false;
    this.batch++;
  }

  private giveHeld(): void {
    const held = this.held;
    const on = this.heldOn;
    this.held = [];
    this.heldOn = undefined;
    this.batch++;
    if (held.length === 0) {
      return;
    }
    const acts = held.map((h: Held) => h.act);
    // one that throws takes none of the others with it
    [on?.before ?? ((): void => {})].concat(acts, [on?.after ?? ((): void => {})]).forEach((act: () => void) => {
      try {
        act();
      } catch (e) {
        hilog.error(DOMAIN, TAG, 'a key held: %{public}s', (e as Error).message);
      }
    });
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
      this.heldLong = false;
      this.giveHeld();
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
