// The app's side of 备份与恢复, as Android's PhoneBackup and Restores: what is here is told to youmo-backup, which makes the
// file and puts a restore's in place; the settings and the engine's revert are done here as it asks.
import { bundleManager, common } from '@kit.AbilityKit';
import { preferences } from '@kit.ArkData';
import { util } from '@kit.ArkTS';
import { fileIo as fs, statfs } from '@kit.CoreFileKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import {
  BackupBuiltIn, BackupCaps, BackupKind, BackupLocal, BackupPending, BackupPlatform, BackupPreview, BackupSkipReason, BackupStep, BackupUndoInfo,
  carriedSettings, Clips, ClipsForBackup, keptTrouble, LearningHold, LentFile, restoredUndone, ThemePack
} from 'libyoumo_ohos.so';
import { localOf, methodsChange, PrefsChange, settingsChange } from './BackupSettings';
import { BackupTasks, Exported } from './BackupTasks';
import { CLIPBOARD_BUSY, CLIPBOARD_FAILED, CLIPBOARD_FULL, CLIPBOARD_UNREAD, KEYBOARD_BUSY, MAIL_WAITS, SETTINGS_UNREAD } from './BackupTexts';
import { BAR_WORKS } from './BarButtons';
import { tooManyText, undoneText } from './BackupTexts';
import { keepLayoutGestures } from './LayoutGestures';
import { LAYOUTS_DIR } from './Layouts';
import { BASE_TEMP, BaseShelf } from './BaseShelf';
import { unpackBuiltIns } from './BuiltInThemes';
import { BUILT_IN_DIR } from './DrawnTheme';
import { INPUT_METHODS } from './InputMethods';
import { LearningEngine } from './LearningEngine';
import { APP_ASSETS, OpenPack } from './Packs';
import { SystemPacks } from './SystemPacks';
import { BuiltinTheme, SettingsStore, THEMES, Writer } from './Settings';
import { mailWaits } from './ClearLearned';
import { anyLeft, committed, ENGINE_DIR, KEPT_DIR, listed, RESTORE_DIR, rootsOf, UNDO_DIR, CLIPBOARD_DIR } from './RestoreFiles';
import { mergeLeft, recoverAtStart, RestoreTurn, TurnDoors } from './RestoreTurn';
import { holdStore, storeFree } from './StoreCalls';
import { BUILT_IN } from './ThemeCards';
import { ThemeTasks } from './ThemeImports';
import { inTurn } from './Turns';
import { WORDS_ASKED } from './Words';

const DOMAIN = 0x5970;
const TAG = 'youmo';
// a restore's files may be in place, the generations not yet told
const RESTORING = 'restoring';
// settings not written with less left were for want of it
const NO_ROOM = 1 << 20;
// in a restore's directory, and where the clipboard takes them in (clips.rs's TO_MERGE)
const FAVORITES = 'staging/clipboard/favorites.json';
// where the engine's directory holds a restored learning until an engine merges it
const RESTORED_LEARNING = 'learn.restore';
// the engine's note of one merged, there till the app has looked at how much it brought
const MERGED_LEARNING = 'learn.restored';
const FAVORITES_TO_MERGE = 'favorites-to-merge.json';
export const BACKUP_OUT = 'backup.out';
export const BACKUP_IN = 'backup.in';
export const KEPT_ZIP = 'kept.zip';
export const THEME_IN = 'theme-import.in';
// how what a page puts beside itself begins: an import's has its own end, as another may begin while it is copied
const TEMPS: string[] = [BACKUP_OUT, BACKUP_IN, KEPT_ZIP, THEME_IN, BASE_TEMP];
export const MAX_FILE = 2 * 1024 * 1024 * 1024;
export const RESTORES: BackupKind[] = [BackupKind.Settings, BackupKind.InputMethods, BackupKind.Learning, BackupKind.EnglishBlocked, BackupKind.CustomPhrase,
  BackupKind.CommonWords, BackupKind.RareChars, BackupKind.QuickPhrase, BackupKind.QuickPhraseState, BackupKind.Dictionary, BackupKind.FcitxConfig,
  BackupKind.Theme, BackupKind.Layout, BackupKind.Favorites, BackupKind.VoiceWriting, BackupKind.AuxCode, BackupKind.Shuangpin];
// what there is a page or a button for here, as Android's: a restore of a backup without one empties it. One too large
// for the backup is left out by youmo-backup
export const OWNS: BackupKind[] = [BackupKind.CustomPhrase, BackupKind.CommonWords, BackupKind.RareChars, BackupKind.VoiceWriting, BackupKind.QuickPhrase,
  BackupKind.FcitxConfig];

// a backup read, to be confirmed
export interface ReadBackup {
  owner: string;
  preview: BackupPreview;
}

function random(): string {
  return util.generateRandomUUID(true).toLowerCase();
}

/** Where an import copies the file picked, [name] one of TEMPS. */
export function importTemp(dir: string, name: string): string {
  return `${dir}/${name}-${util.generateRandomUUID()}`;
}

// a failure of the clipboard's or the quick phrases' files as BackupTexts knows it
function refusedBy(message: string): string {
  switch (keptTrouble(message)) {
    case 'Busy':
      return CLIPBOARD_BUSY;
    case 'Full':
      return CLIPBOARD_FULL;
    case 'Unread':
      return CLIPBOARD_UNREAD;
    default:
      return CLIPBOARD_FAILED;
  }
}

/** What the last process left in [dir]. */
export function sweepTemps(dir: string): void {
  let names: string[] = [];
  try {
    names = fs.listFileSync(dir);
  } catch (e) {
    hilog.warn(DOMAIN, TAG, 'temps left: %{public}s', (e as Error).message);
  }
  names.filter((n: string) => TEMPS.some((t: string) => n.startsWith(t))).forEach((n: string) => {
    // one that stays does not keep the rest
    try {
      fs.unlinkSync(`${dir}/${n}`);
    } catch (e) {
      hilog.warn(DOMAIN, TAG, 'temp left: %{public}s', (e as Error).message);
    }
  });
}

export class Restores {
  // [start]'s recovery, over: what it left untold ([tooMany]) is the home page's to say
  static started: Promise<void> = Promise.resolve();
  // this process's, another each start
  private static readonly launch: string = random();
  // not over: neither a backup nor a restore can be made
  static pending: BackupPending | undefined = undefined;
  private readonly context: common.Context;
  private readonly store: SettingsStore;
  // the last restore's settings, as its step gave them, and its backup's platform: kept till told, a restore gone on
  // with later in this run told too. A start after it knows neither.
  private static brought: string | undefined = undefined;
  private static from: string | undefined = undefined;
  // of its imported words, those let go for the keyboard's memory (undefined: not done), till told
  private static dropped: number | undefined = 0;

  // [store]: a test's
  constructor(context: common.Context, store: SettingsStore = SettingsStore.of(context, Writer.APP)) {
    this.context = context;
    this.store = store;
  }

  // the last process may have died with a restore committed, or a backup beside its page
  static start(context: common.Context): void {
    const restores = new Restores(context);
    if (restores.shared) {
      Restores.started = restores.recover().catch((e: Error) => hilog.warn(DOMAIN, TAG, 'restore: %{public}s', e.message))
        // what a new text pack or version leaves owed
        .then(() => restores.compile());
    }
    sweepTemps(context.cacheDir);
  }

  // one at a time, the start's recovery among them, and with the themes' page's changes
  private static inTurn<T>(work: () => Promise<T>): Promise<T> {
    return inTurn(work);
  }

  get shared(): boolean {
    return this.store.shared;
  }

  private path(name: string): string {
    return this.store.dataFiles.path(name);
  }

  private get group(): string {
    return this.path('').replace(/\/$/, '');
  }

  private tasks(): BackupTasks {
    return new BackupTasks(rootsOf(this.group), Restores.launch);
  }

  private values(): Map<string, preferences.ValueType> {
    const values = this.store.appValues();
    if (values === undefined) {
      throw new Error(SETTINGS_UNREAD);
    }
    return values;
  }

  private local(): BackupLocal {
    return localOf(this.values(), carriedSettings());
  }

  private async settled(): Promise<void> {
    await this.store.migrate();
    const s = this.store.read();
    if (!s.appOk || !s.imeOk || !s.phrasesOk || !s.commonWordsOk || !s.rareCharsOk || !s.voiceWritingOk) {
      throw new Error(SETTINGS_UNREAD);
    }
    if (mailWaits(s)) {
      throw new Error(MAIL_WAITS);
    }
  }

  private async caps(): Promise<BackupCaps> {
    await unpackBuiltIns(this.context, this.store);
    const packs = await ThemeTasks.listNow(this.path(BUILT_IN_DIR));
    const themes = THEMES.map((t: BuiltinTheme) => {
      const b: BackupBuiltIn = { id: t.name, here: t.name, light: t.light, dark: t.dark };
      return b;
    }).concat(packs.packs.filter((p: ThemePack) => BUILT_IN.includes(p.id)).map((p: ThemePack) => {
      const b: BackupBuiltIn = { id: p.id, here: p.id, light: p.light, dark: p.dark };
      return b;
    }));
    const group = this.group;
    return {
      platform: BackupPlatform.Ohos, appVersion: this.version().versionName, restores: RESTORES, owns: OWNS, themes: themes,
      inputMethods: INPUT_METHODS.map((m: string[]) => m[0]), free: [{ volume: group, free: statfs.getFreeSizeSync(group), disk: 0 }]
    };
  }

  private version(): bundleManager.BundleInfo {
    return bundleManager.getBundleInfoForSelfSync(bundleManager.BundleFlag.GET_BUNDLE_INFO_DEFAULT);
  }

  // an engine of the app's on the learning with what the keyboard's has; undefined without a pack
  private async onStore<T>(use: (engine: LearningEngine | undefined) => Promise<T>): Promise<T> {
    if (!await storeFree(this.path(ENGINE_DIR))) {
      throw new Error(KEYBOARD_BUSY);
    }
    const resources = this.context.resourceManager;
    const pack: OpenPack | undefined = new SystemPacks(this.store, this.context).toUse().pack;
    const lent: LentFile[] = [];
    try {
      if (pack === undefined) {
        return await use(undefined);
      }
      APP_ASSETS.forEach((name: string) => {
        const r = resources.getRawFdSync(name);
        lent.push({ name: name, fd: r.fd, offset: r.offset, length: r.length });
      });
      return await use({
        fd: pack.fd, offset: pack.offset, length: pack.length, lent: lent, dir: this.path(ENGINE_DIR), offsetMs: -new Date().getTimezoneOffset() * 60000,
        addresses: this.path('')
      });
    } finally {
      lent.forEach((l: LentFile) => resources.closeRawFdSync(l.name));
      pack?.close();
    }
  }

  // no engine on the learning while [work] puts files in place
  private async held<T>(work: () => Promise<T>): Promise<T> {
    const hold: LearningHold | undefined = await holdStore(this.path(ENGINE_DIR));
    if (hold === undefined) {
      throw new Error(KEYBOARD_BUSY);
    }
    if (!hold.held) {
      throw new Error(hold.why === null ? KEYBOARD_BUSY : refusedBy(hold.why));
    }
    try {
      return await work();
    } finally {
      hold.release();
    }
  }

  // the backup made into [out], the caller's to delete
  export(out: string, now: number): Promise<Exported> {
    return Restores.inTurn(async () => {
      await this.settled();
      await this.refuseWhilePending();
      const caps = await this.caps();
      const local = this.local();
      const favorites = this.favorites();
      const done = await this.onStore((engine: LearningEngine | undefined) => this.tasks().export(caps, {
        build: this.version().versionCode, created: now, settingsJson: local.settingsJson, inputMethodsJson: local.inputMethodsJson, favorites: favorites?.all ?? [],
        clipFolders: favorites?.folders ?? [], customThemes: [], android: []
      }, engine, out));
      done.favorites = favorites !== undefined;
      return done;
    });
  }

  // undefined where they do not read, which is not none
  private favorites(): ClipsForBackup | undefined {
    try {
      return new Clips(this.path(CLIPBOARD_DIR)).forBackup();
    } catch (e) {
      const why = refusedBy((e as Error).message);
      if (why === CLIPBOARD_BUSY || why === CLIPBOARD_FULL) {
        throw new Error(why);
      }
      hilog.warn(DOMAIN, TAG, 'favourites not read for a backup: %{public}s', (e as Error).message);
      return undefined;
    }
  }

  private async refuseWhilePending(): Promise<void> {
    if (committed(this.group)) {
      await this.goOn();
    }
    if (Restores.pending !== undefined) {
      throw new Error('Busy');
    }
  }

  // [file] read and checked, with what it would do; the phone's data as it was
  inspect(file: string): Promise<ReadBackup> {
    return Restores.inTurn(async () => {
      await this.settled();
      await this.refuseWhilePending();
      if (fs.statSync(file).size > MAX_FILE) {
        throw new Error('TooBig');
      }
      const owner = random();
      const tasks = this.tasks();
      const preview = await tasks.inspect(file, await this.caps(), owner);
      try {
        await this.checkThemes(tasks, owner, preview);
      } catch (e) {
        await this.discard(owner);
        throw e as Error;
      }
      const read: ReadBackup = { owner: owner, preview: preview };
      return read;
    });
  }

  // one whose pictures or fonts the system does not open is left out, as at an import
  private async checkThemes(tasks: BackupTasks, owner: string, preview: BackupPreview): Promise<void> {
    const dir = `${this.group}/${RESTORE_DIR}/${owner}/staging/themes`;
    const bad: string[] = [];
    const unset: string[] = [];
    for (const id of listed(dir)) {
      if (!await ThemeTasks.reads(`${dir}/${id}`)) {
        (await tasks.leaveTheme(owner, id)).forEach((key: string) => unset.push(key));
        bad.push(id);
      }
    }
    Restores.skipped(preview, BackupKind.Theme, BackupSkipReason.BadItem, bad);
    Restores.skipped(preview, BackupKind.Settings, BackupSkipReason.ThemeMissing, unset);
  }

  private static skipped(preview: BackupPreview, kind: BackupKind, reason: BackupSkipReason, names: string[]): void {
    if (names.length === 0) {
      return;
    }
    preview.skip.push({ kind: kind, reason: reason, count: names.length, examples: names.slice(0, 3) });
    const restored = preview.restore.find((r) => r.kind === kind);
    if (restored !== undefined) {
      restored.count -= names.length;
      preview.restore = preview.restore.filter((r) => r.count > 0);
    }
  }

  heartbeat(owner: string): void {
    this.tasks().tell('heartbeat', owner).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'restore: %{public}s', e.message));
  }

  discard(owner: string): Promise<void> {
    return this.tasks().tell('discard', owner).catch((e: Error) => hilog.warn(DOMAIN, TAG, 'restore: %{public}s', e.message));
  }

  // thrown, nothing was changed; else done, or [pending] says what is left
  restore(owner: string, from: string): Promise<void> {
    const extra: BackupStep[] = fs.accessSync(`${this.group}/${RESTORE_DIR}/${owner}/${FAVORITES}`) ?
      [{ src: FAVORITES, root: CLIPBOARD_DIR, rel: FAVORITES_TO_MERGE }] : [];
    return this.change((tasks: BackupTasks) => {
      Restores.brought = undefined;
      Restores.from = from;
      return tasks.commit(owner, this.local(), extra);
    }, () => this.takeIn()).then(() => Restores.inTurn(() => this.merge()));
  }

  // the favourites of a restore before this one, which this one's would go over. Before the restore holds the clipboard's
  // lock, which this takes itself. Thrown, nothing is changed
  private takeIn(): void {
    const clipboard = this.path(CLIPBOARD_DIR);
    if (!fs.accessSync(`${clipboard}/${FAVORITES_TO_MERGE}`)) {
      return;
    }
    try {
      new Clips(clipboard).takeIn();
    } catch (e) {
      const why = (e as Error).message;
      hilog.warn(DOMAIN, TAG, 'favourites to merge not taken in: %{public}s', why);
      // told by its cause: else every restore fails alike, and of one that does not read only a clear ends it
      throw new Error(refusedBy(why));
    }
  }

  // the restored learning merged here, as the engine opens: one that fails waits for the keyboard's, and is looked at
  // at the app's next start
  private async merge(): Promise<void> {
    if (Restores.pending !== undefined) {
      return;
    }
    const engines = this.path(ENGINE_DIR);
    const dropped = await mergeLeft({
      waits: () => listed(`${engines}/${RESTORED_LEARNING}`).length > 0 || fs.accessSync(`${engines}/${MERGED_LEARNING}`),
      merge: () => this.onStore((engine: LearningEngine | undefined) => engine === undefined ? Promise.resolve<number | undefined>(0) : BackupTasks.merge(engine)),
      warn: (e: Error) => hilog.warn(DOMAIN, TAG, 'restore: the learning waits: %{public}s', e.message)
    });
    if (dropped !== 0) {
      Restores.dropped = dropped;
    }
  }

  // [dropped], once: '' for none
  static tooMany(): string {
    const dropped = Restores.dropped;
    Restores.dropped = 0;
    return tooManyText(dropped);
  }

  // what a restore now over brought that this keyboard does not do, once: '' for nothing
  undone(): string {
    const brought = Restores.brought;
    const from = Restores.from;
    if (Restores.pending !== undefined || brought === undefined || from === undefined) {
      return '';
    }
    Restores.forget();
    return undoneText(restoredUndone(brought, from, `${this.group}/${LAYOUTS_DIR}`, BAR_WORKS), from);
  }

  private static forget(): void {
    Restores.brought = undefined;
    Restores.from = undefined;
  }

  undo(): Promise<void> {
    return this.change((tasks: BackupTasks) => {
      Restores.forget();
      Restores.dropped = 0;
      return tasks.undo(random(), this.local());
    }, () => this.takeInKept());
  }

  // the favourites a restore brought stay after its undo, whether or not anything read them since; a clipboard that does
  // not read keeps no one from the undo
  private takeInKept(): void {
    try {
      this.takeIn();
    } catch (e) {
      if ((e as Error).message !== CLIPBOARD_UNREAD) {
        throw e as Error;
      }
    }
  }

  abandon(): Promise<BackupPending> {
    return Restores.inTurn(() => this.committing((tasks: BackupTasks) => {
      Restores.forget();
      return tasks.abandon();
    }));
  }

  private change(commit: (tasks: BackupTasks) => Promise<BackupPending>, before: () => void = () => {}): Promise<void> {
    return Restores.inTurn(async () => {
      await this.settled();
      await this.refuseWhilePending();
      before();
      await this.committing(commit);
    });
  }

  private async committing(commit: (tasks: BackupTasks) => Promise<BackupPending>): Promise<BackupPending> {
    const tasks = this.tasks();
    const p = await new RestoreTurn(this.doors(tasks), Restores.pending).run(() => commit(tasks));
    Restores.pending = p.stillPending ? p : undefined;
    if (p.abandoning) {
      Restores.forget();
    }
    if (p.reason !== undefined || p.fails > 0) {
      hilog.warn(DOMAIN, TAG, 'restore: %{public}s, failed %{public}d times', p.reason ?? '', p.fails);
    }
    return p;
  }

  private doors(tasks: BackupTasks): TurnDoors {
    return {
      committed: () => committed(this.group),
      held: (work: () => Promise<void>) => this.held(work),
      begin: () => this.values().get(RESTORING) === true ? Promise.resolve() : this.store.change([[RESTORING, true]], []),
      over: (placed: boolean) => this.over(placed),
      begins: (turn: string, step: string) => tasks.begins(turn, step),
      write: (step: string, p: BackupPending) => {
        if (step === 'settings' && Restores.from !== undefined) {
          Restores.brought = p.settingsJson;
        }
        const change: PrefsChange = step === 'settings' ? settingsChange(p.settingsJson ?? '', this.values(), carriedSettings()) :
          methodsChange(p.inputMethodsJson ?? '');
        return this.store.change(change.puts, change.removes);
      },
      revert: () => this.onStore((engine: LearningEngine | undefined) => engine === undefined ? Promise.resolve(false) : BackupTasks.revert(engine)),
      done: (turn: string, step: string) => tasks.done(turn, step),
      failed: (turn: string) => tasks.tell('failed', turn, statfs.getFreeSizeSync(this.group) < NO_ROOM ? 'NoRoom' : ''),
      recover: () => tasks.recover(),
      compile: () => this.compile(),
      // an error of the settings' may hold a value
      warn: (what: string, e: Error) => hilog.error(DOMAIN, TAG, 'restore, %{public}s: %{private}s', what, e.message)
    };
  }

  // a failure is told by 基础词库, which compiles again as it opens; after a restore or a start it is not tried again, nor what ended the app twice
  private compile(): void {
    new BaseShelf(this.context).updateOwed(true)
      .catch((e: Error) => hilog.warn(DOMAIN, TAG, 'base after a restore: %{public}s', e.message));
  }

  // the files may be others now, and the learning: its lists, where the keyboard ever made them, are asked for anew, else a
  // page of them opened after its next field has those of before
  private over(placed: boolean): Promise<void> {
    const puts: [string, preferences.ValueType][] = [[RESTORING, committed(this.group)]];
    if (placed && this.store.read().wordsAnswered !== '') {
      puts.push([WORDS_ASKED, `${Date.now()}`]);
    }
    return this.store.reread(puts).then(() => keepLayoutGestures(this.store));
  }

  // at the app's start, and before anything else is done: what was committed is gone on with
  recover(): Promise<void> {
    return Restores.inTurn(async () => {
      await this.store.migrate();
      const dir = this.group;
      await recoverAtStart({
        committed: () => committed(dir),
        anyLeft: () => anyLeft(dir),
        goOn: () => this.goOn(),
        recover: () => this.tasks().recover(),
        setPending: (p: BackupPending | undefined) => {
          Restores.pending = p;
        },
        restoring: () => this.values().get(RESTORING) === true,
        over: () => this.over(true),
        merge: () => this.merge(),
        compile: () => this.compile()
      });
    });
  }

  // thrown, nothing is committed any more
  private async goOn(): Promise<void> {
    try {
      await this.committing((tasks: BackupTasks) => tasks.recover());
    } catch (e) {
      Restores.pending = undefined;
      Restores.forget();
      hilog.error(DOMAIN, TAG, 'restore: %{public}s', (e as Error).message);
    }
  }

  async undoInfo(): Promise<BackupUndoInfo | undefined> {
    await this.store.migrate();
    return Restores.pending === undefined && fs.accessSync(`${this.group}/${UNDO_DIR}`) ? this.tasks().undoInfo() : undefined;
  }

  // the learning or the clipboard cleared: no undo brings it back
  async dropUndo(): Promise<void> {
    if (anyLeft(this.group)) {
      await this.tasks().tell('dropUndo');
    }
  }

  // the old files of restores given up unread
  kept(): string | undefined {
    const dir = `${this.group}/${KEPT_DIR}`;
    return listed(dir).length > 0 ? dir : undefined;
  }

  dropKept(): Promise<void> {
    return this.tasks().tell('dropKept');
  }
}
