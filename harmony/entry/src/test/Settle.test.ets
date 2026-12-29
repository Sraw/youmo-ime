import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { PHRASES } from '../main/ets/common/Phrases';
import { FUZZY, HAPTIC, Settings, settingsAfter, SettingsStore, USE_HABITS, Writer } from '../main/ets/common/Settings';
import { clearAsk, clearNotes, clearStatus, clearToDo } from '../main/ets/common/ClearLearned';
import { SeenFiles } from '../main/ets/common/SettingsFiles';
import { DoneNotes, Mailbox, SettleDoors, SettleHost, Settler } from '../main/ets/common/Settle';
import { COMMON_WORDS } from '../main/ets/common/CommonWords';
import { NINE_KEYS, PINYIN_KEYBOARD } from '../main/ets/common/Layouts';
import { RARE_CHARS } from '../main/ets/common/RareChars';
import {
  EXPORT_ASKED, EXPORT_KEPT, Exported, exportFailed, exportRemakes, exportUnsaved, IMPORT_ASKED, IMPORT_TRIED, ImportAsk, importAskedToo, ImportCounts, Imports, importsToDo, importStatus
} from '../main/ets/common/WordFiles';
import {
  ADDED, EnglishRow, ImportBatch, ItemRow, listsOf, opsMissed, opsOf, queued, WORD_OPS, WordOp, WordPut, WordsGone, WordRow, WORDS_ASKED
} from '../main/ets/common/Words';
import { Disk, Process } from './Settings.test';
import { answerOf, askedAgain, askOf, AUTO_BACKUP, BACKUP_ASK, KeptList, KeptRestored, opsLeft, RESTORE } from '../main/ets/common/KeptBackups';

const APP = 'group.1516753898738609155/settings';
const IME = 'group.1516753898738609155/settings-ime';

// an engine as it opens, the habits on; what is done to the learning is noted in [did]
class Doors implements SettleDoors {
  habits: boolean = true;
  phrases: string = '';
  commonWords: string = '';
  rareChars: string = '';
  kept: boolean = true;
  habitsFail: boolean = false;
  clearFails: boolean = false;
  exportFails: boolean = false;
  outcome: string = 'words';
  readonly did: string[];

  constructor(did: string[]) {
    this.did = did;
  }

  options: string = '';

  setOptions(options: string[][]): void {
    this.options = options.map((o: string[]) => o.join('=')).join();
  }

  setAdditions(phrases: string, commonWords: string, rareChars: string): void {
    this.rareChars = rareChars;
    this.phrases = phrases;
    this.commonWords = commonWords;
  }

  setUseHabits(on: boolean): void {
    if (this.habitsFail) {
      throw new Error('not set');
    }
    this.habits = on;
  }

  clearLearned(all: boolean): boolean {
    if (this.clearFails) {
      throw new Error('not written');
    }
    this.did.push(all ? 'clear all' : 'clear');
    return true;
  }

  keeps(): boolean {
    return this.kept;
  }

  refusals: number = 0;
  fullDisk: boolean = false;

  refused(): number {
    return this.refusals;
  }

  putWord(text: string, pinyin: string, block: boolean): WordPut {
    this.did.push(`add ${text}`);
    this.refusals += this.fullDisk ? 1 : 0;
    return { outcome: 'put' };
  }

  removeWords(kind: string, rows: WordRow[]): WordsGone {
    return { count: rows.length, undo: rows.map((r: WordRow) => r.text).join() };
  }
  undoRemoval(undo: string): string {
    this.did.push(`undone ${undo}`);
    return 'done';
  }
  editWord(kind: string, word: WordRow, text: string, pinyin: string): WordPut {
    return { outcome: 'invalid' };
  }

  // one learned word for each thing done, so a list tells when it was made
  userWords(kind: string): WordRow[] {
    return this.did.map((d: string): WordRow => {
      return { text: d, pinyin: '', count: 1, lastUsed: 0, idle: 0, order: 0, table: '' };
    });
  }

  listItems(list: string): ItemRow[] {
    return [];
  }

  removeItems(list: string, items: ItemRow[]): number {
    return 0;
  }

  importBatches(): ImportBatch[] {
    return [];
  }

  dropImport(batch: ImportBatch): number {
    return 0;
  }

  exportWords(to: string): Exported {
    if (this.exportFails) {
      throw new Error('disk full');
    }
    this.did.push('export');
    return { install: '7', empty: false };
  }

  // done while one is imported, as the app may
  importing: () => void = () => {};

  importPrepared(from: string, name: string, words: number | undefined): ImportCounts {
    this.did.push(words === undefined ? 'import backup' : 'import');
    this.importing();
    return { outcome: this.outcome, imported: 1, added: 0, blocked: 0, unread: 0 };
  }

  autoBackup: boolean | undefined = undefined;

  setAutoBackup(on: boolean): void {
    this.autoBackup = on;
  }

  keptBackups(): KeptList {
    return { backups: [{ name: 'b1', time: 1, day: 7, own: true }], canRevert: this.did.includes('restore b1'), revertTime: null };
  }

  restoreKept(name: string): KeptRestored {
    this.did.push(`restore ${name}`);
    return { outcome: 'restored', dropped: 0 };
  }

  deleteBackup(name: string): void {
    this.did.push(`delete ${name}`);
  }

  revertRestore(): KeptRestored {
    this.did.push('revert');
    return { outcome: 'restored', dropped: 0 };
  }

  englishWords(): EnglishRow[] {
    return [];
  }

  addEnglishWord(text: string): boolean {
    return true;
  }

  forgetEnglishWords(texts: string[]): WordsGone {
    return { count: texts.length, undo: '' };
  }

  restoreEnglishCorrection(texts: string[]): void {
  }
}

// the keyboard's process: started again by making another on the same disks
class Keyboard {
  readonly side: Process;
  readonly own: Process;
  readonly mail: Mailbox;
  settings: Settings = new Settings();
  typing: boolean = false;
  doors: Doors;
  settler: Settler;
  private readonly did: string[];
  private readonly imports: Imports = new Imports();

  constructor(group: Disk, sandbox: Disk, did: string[]) {
    this.side = new Process(group);
    this.side.instant = true;
    this.own = new Process(sandbox);
    this.mail = new Mailbox(new SettingsStore(this.side, Writer.KEYBOARD, this.side, new SeenFiles(this.own)), new DoneNotes(this.own));
    this.did = did;
    this.doors = new Doors(did);
    this.settler = this.settlerOf(this.doors);
  }

  holds: boolean = false;
  waiting: (() => void)[] = [];
  dropped: () => void = () => {};

  /** What waits now is run. */
  passed(): void {
    this.waiting.splice(0).forEach((f: () => void) => f());
  }

  private settlerOf(doors: Doors): Settler {
    const host: SettleHost = {
      live: () => this.doors === doors,
      idle: () => !this.typing,
      settings: () => this.settings,
      dropTyped: () => {
        this.did.push('typed dropped');
        this.dropped();
      },
      clearSymbols: () => {
        this.did.push('symbols');
      },
      // at once, but where a case holds them, or types
      later: (f: () => void) => {
        this.waiting.push(f);
        if (!this.holds && !this.typing) {
          this.passed();
        }
      },
      reopen: () => {
        this.did.push('reopened');
        this.reopen();
        this.settler.settle(this.mail);
      }
    };
    return new Settler(doors, host, this.imports);
  }

  // another engine, as after the first unlock
  reopen(): void {
    this.doors = new Doors(this.did);
    this.settler = this.settlerOf(this.doors);
  }

  // a field's start
  field(): void {
    this.settings = settingsAfter(this.settings, this.mail.store.read());
    this.settler.settle(this.mail);
  }
}

// the app and the keyboard's two disks: the data group's and its own sandbox's
class Phone {
  readonly group: Disk = new Disk();
  readonly sandbox: Disk = new Disk();
  readonly appSandbox: Disk = new Disk();
  readonly did: string[] = [];
  readonly app: SettingsStore;

  constructor() {
    const side = new Process(this.group);
    side.instant = true;
    this.app = new SettingsStore(side, Writer.APP, side, new SeenFiles(new Process(this.appSandbox)));
    this.app.put(WORDS_ASKED, '1');
    this.app.read();
  }

  // the app's process started again
  restarted(): SettingsStore {
    const side = new Process(this.group);
    side.instant = true;
    return new SettingsStore(side, Writer.APP, side, new SeenFiles(new Process(this.appSandbox)));
  }

  keyboard(): Keyboard {
    return new Keyboard(this.group, this.sandbox, this.did);
  }

  clear(all: boolean, dropExport: boolean = false): void {
    clearAsk(this.app.read(), all, Date.now(), Math.random(), dropExport, false).forEach((w: [string, preferences.ValueType]) => {
      this.app.put(w[0], w[1]);
    });
  }

  add(text: string): void {
    this.ask({ id: 0, op: 'add', kind: ADDED, text: text, pinyin: '', rows: [] });
  }

  // its id
  ask(op: WordOp): number {
    const s = this.app.read();
    const ops = queued(opsOf(s.wordOps), s.wordsDone, op, Date.now());
    this.app.put(WORD_OPS, JSON.stringify(ops));
    return ops[ops.length - 1].id;
  }

  // what the keyboard last listed, as done by then
  listed(): string {
    return listsOf(this.app.read().words).learned.map((w: WordRow) => w.text).join();
  }
}

// word lists asked for on the app's page, the first with the id 5; how many
function importing(p: Phone, ...names: string[]): number {
  names.forEach((name: string, i: number) => p.app.put(IMPORT_ASKED, importAskedToo(p.app.read(), { id: 5 + i, name: name, words: 1 })));
  return names.length;
}

// a word list and a backup waiting
function queueing(p: Phone, listFirst: boolean): void {
  const asks: ImportAsk[] = [{ id: 5, name: '表.txt', words: 1 }, { id: 6, name: '学.fxlb', words: -1 }];
  (listFirst ? asks : asks.reverse()).forEach((a: ImportAsk) => p.app.put(IMPORT_ASKED, importAskedToo(p.app.read(), a)));
}

// what a field's start writes once something else is written
function written(): Promise<void> {
  return new Promise<void>((resolve: () => void) => {
    setTimeout(resolve, 20);
  });
}

export default function settleTest() {
  describe('Settler', () => {
    it('backups_are_restored_once_and_listed_with_the_auto_switch_told', 0, async () => {
      const p = new Phone();
      p.app.put(AUTO_BACKUP, false);
      const s = p.app.read();
      p.app.put(BACKUP_ASK, askedAgain(askOf(s.backupAsk), answerOf(s.backupAnswer), { id: 0, op: RESTORE, name: 'b1' }, Date.now()));
      const k = p.keyboard();
      k.field();
      await written();
      expect(k.doors.autoBackup).assertFalse();
      expect(p.did.join()).assertEqual('restore b1,typed dropped');
      const answer = answerOf(p.app.read().backupAnswer);
      expect(answer.backups.length).assertEqual(1);
      expect(answer.canRevert).assertTrue();
      // the words listed again after it
      expect(p.listed()).assertEqual('restore b1,typed dropped');
      // a later field, or another keyboard, does not do it again
      k.field();
      p.keyboard().field();
      await written();
      expect(p.did.filter((d: string) => d === 'restore b1').length).assertEqual(1);
    });
    // @Uat("WD-126")
    it('a_removal_the_keyboard_has_done_is_undone_by_a_later_keyboard', 0, async () => {
      const p = new Phone();
      const row: WordRow = { text: '甲', pinyin: '', count: 0, lastUsed: 0, idle: 0, order: 0, table: '' };
      const removal = p.ask({ id: 0, op: 'remove', kind: ADDED, text: '', pinyin: '', rows: [row] });
      p.keyboard().field();
      await written();
      // listed again meanwhile, for a page opened anew
      p.app.put(WORDS_ASKED, '2');
      p.keyboard().field();
      await written();
      p.ask({ id: 0, op: 'undo', kind: ADDED, text: '', pinyin: '', rows: [row], of: removal });
      p.keyboard().field();
      await written();
      expect(p.did.filter((d: string) => d.startsWith('undone')).join()).assertEqual('undone 甲');
      const s = p.app.read();
      expect(opsMissed(opsOf(s.wordOps), s.wordsDone, s.wordResults).join()).assertEqual('');
    });

    it('lists_asked_for_alone_wait_for_the_keyboard_to_show_and_for_the_word_typed', 0, async () => {
      const p = new Phone();
      p.app.put(WORDS_ASKED, '6');
      const k = p.keyboard();
      k.holds = true;
      const answered = (): string => p.app.read().wordsAnswered;
      const waits = (): number => k.waiting.length;
      // none written yet: at once
      k.field();
      await written();
      expect(waits()).assertEqual(0);
      expect(answered()).assertEqual('6');
      p.app.put(WORDS_ASKED, '7');
      k.field();
      k.field();
      await written();
      expect(waits()).assertEqual(1);
      expect(answered()).assertEqual('6');
      k.typing = true;
      k.passed();
      await written();
      expect(waits()).assertEqual(1);
      expect(answered()).assertEqual('6');
      k.typing = false;
      k.passed();
      await written();
      expect(waits()).assertEqual(0);
      expect(answered()).assertEqual('7');
      // the engine closed meanwhile: the next one's
      p.app.put(WORDS_ASKED, '8');
      k.field();
      k.reopen();
      k.passed();
      await written();
      expect(answered()).assertEqual('7');
      k.field();
      k.passed();
      await written();
      expect(answered()).assertEqual('8');
      // what is to be done to them is done at once, and they are listed with it
      p.ask({ id: 0, op: 'add', kind: '', text: '甲', pinyin: '', rows: [] });
      p.app.put(WORDS_ASKED, '9');
      k.field();
      await written();
      expect(waits()).assertEqual(0);
      expect(answered()).assertEqual('9');
    });

    it('the_lists_of_before_a_clear_are_written_over_at_once', 0, async () => {
      const p = new Phone();
      p.app.put(WORDS_ASKED, '7');
      const k = p.keyboard();
      k.field();
      await written();
      k.holds = true;
      const before = p.app.read().words;
      p.clear(false);
      k.field();
      await written();
      expect(k.waiting.length).assertEqual(0);
      const after = p.app.read();
      expect(after.wordsAnswered).assertEqual(after.wordsAsked);
      expect(after.words === before).assertFalse();
      expect(p.listed()).assertEqual('clear,symbols');
    });

    // @Uat("WD-126")
    it('the_words_removed_leave_the_notes_with_a_clear_or_once_too_old_to_undo', 0, async () => {
      const row: WordRow = { text: '甲', pinyin: '', count: 0, lastUsed: 0, idle: 0, order: 0, table: '' };
      const field = async (p: Phone): Promise<string> => {
        p.keyboard().field();
        await written();
        return p.sandbox.folder.get('requests-done.json') ?? '';
      };
      const cleared = new Phone();
      cleared.ask({ id: 0, op: 'remove', kind: ADDED, text: '', pinyin: '', rows: [row] });
      expect((await field(cleared)).includes('甲')).assertTrue();
      cleared.clear(true);
      const notes = await field(cleared);
      expect(notes.length > 0 && !notes.includes('甲')).assertTrue();

      // two seconds left of the hour
      const removal = Date.now() - 3598 * 1000;
      const left = new Phone();
      const asked = new Phone();
      for (const p of [left, asked]) {
        p.app.put(WORD_OPS, JSON.stringify([{ id: removal, op: 'remove', kind: ADDED, text: '', pinyin: '', rows: [row] }]));
        expect((await field(p)).includes('甲')).assertTrue();
      }
      asked.app.put(WORD_OPS, JSON.stringify([
        { id: removal + 3599 * 1000, op: 'undo', kind: ADDED, text: '', pinyin: '', rows: [row], of: removal }
      ]));
      await new Promise<void>((resolve: () => void) => {
        setTimeout(resolve, 2100);
      });
      const old = await field(left);
      expect(old.length > 0 && !old.includes('甲')).assertTrue();
      // asked for in time, done later
      expect((await field(asked)).includes('甲')).assertFalse();
      expect(asked.did.filter((d: string) => d.startsWith('undone')).join()).assertEqual('undone 甲');
    });

    // @Uat("WD-126")
    it('a_removal_is_undone_though_the_keyboard_was_killed_before_its_lists_were_written', 0, async () => {
      const p = new Phone();
      p.keyboard().field();
      await written();
      const before = new Map(p.group.folder);
      const row: WordRow = { text: '甲', pinyin: '', count: 0, lastUsed: 0, idle: 0, order: 0, table: '' };
      const removal = p.ask({ id: 0, op: 'remove', kind: ADDED, text: '', pinyin: '', rows: [row] });
      p.keyboard().field();
      await written();
      // of all it wrote only the mark it makes at once is left
      p.group.files.delete(IME);
      p.group.folder.clear();
      before.forEach((text: string, name: string) => p.group.folder.set(name, text));
      p.ask({ id: 0, op: 'undo', kind: ADDED, text: '', pinyin: '', rows: [row], of: removal });
      const later = p.keyboard();
      later.field();
      later.field();
      later.field();
      expect(p.did.filter((d: string) => d.startsWith('undone')).join()).assertEqual('undone 甲');
    });

    it('the_habits_are_off_though_the_phrases_file_does_not_read', 0, () => {
      const p = new Phone();
      p.app.put(PHRASES, 'dz,1=北京');
      p.app.put(USE_HABITS, false);
      // the data directory not found yet at the first field
      const k = p.keyboard();
      k.side.dataFound = false;
      k.field();
      expect(k.doors.habits).assertFalse();
      expect(k.settings.useHabits).assertFalse();
      k.side.dataFound = true;
      k.field();
      expect(k.doors.phrases).assertEqual('dz,1=北京');
      // the file gone
      p.group.folder.delete('host/pinyin/customphrase');
      const later = p.keyboard();
      later.field();
      expect(later.doors.habits).assertFalse();
      // and the page can still turn them on
      p.app.put(USE_HABITS, true);
      later.field();
      expect(later.doors.habits).assertTrue();
    });

    it('the_habits_turned_off_while_typing_are_off_though_the_rest_stays_as_last_read', 0, () => {
      const p = new Phone();
      p.app.put(PHRASES, 'a,1=甲');
      const k = p.keyboard();
      k.field();
      expect(k.doors.habits).assertTrue();
      p.app.put(USE_HABITS, false);
      p.app.put(PHRASES, 'b,1=乙');
      k.side.unreadableData = ['host/pinyin/customphrase'];
      k.field();
      expect(k.doors.habits).assertFalse();
      expect(k.doors.phrases).assertEqual('a,1=甲');
      // another engine meanwhile has the phrases last read
      k.reopen();
      k.field();
      expect(k.doors.habits).assertFalse();
      expect(k.doors.phrases).assertEqual('a,1=甲');
      p.app.put(USE_HABITS, true);
      k.field();
      expect(k.doors.habits).assertTrue();
      p.app.put(USE_HABITS, false);
      k.side.unreadable = ['settings-ime'];
      k.field();
      expect(k.doors.habits).assertFalse();
    });

    it('a_change_made_in_the_app_shows_though_the_keyboards_own_file_does_not_read', 0, async () => {
      const p = new Phone();
      p.add('幽默');
      const k = p.keyboard();
      k.field();
      await written();
      const did = p.did.length;
      p.app.put(PINYIN_KEYBOARD, NINE_KEYS);
      p.app.put(FUZZY, '["L_N"]');
      p.clear(false);
      // as a lost one does: empty, with the keyboard's note that it was not
      const kept = p.group.files.get(IME) as Map<string, preferences.ValueType>;
      p.group.files.delete(IME);
      const later = p.keyboard();
      later.settings = k.settings;
      later.field();
      expect(later.settings.pinyinKeyboard).assertEqual(NINE_KEYS);
      expect(later.settings.fuzzy.join()).assertEqual('L_N');
      expect(later.settings.useHabits).assertTrue();
      // the word asked for is not added again, nor the clear done, and nothing is written over the file
      expect(p.did.slice(did).join()).assertEqual('');
      expect(p.group.files.has(IME)).assertFalse();
      p.group.files.set(IME, kept);
      later.field();
      expect(later.settings.imeOk).assertTrue();
      expect(p.did.length > did).assertTrue();
    });

    it('the_habits_are_off_while_the_settings_do_not_read', 0, () => {
      const p = new Phone();
      const k = p.keyboard();
      k.side.unreadable = ['settings'];
      k.field();
      expect(k.doors.habits).assertFalse();
      k.side.unreadable = [];
      k.field();
      expect(k.doors.habits).assertTrue();
      k.side.unreadable = ['settings'];
      k.field();
      expect(k.doors.habits).assertFalse();
    });

    it('an_apps_file_that_reads_empty_after_it_was_written_is_one_not_read', 0, () => {
      const p = new Phone();
      p.app.put(FUZZY, '["L_N"]');
      p.app.put(USE_HABITS, false);
      const k = p.keyboard();
      k.field();
      const held = p.group.files.get(APP) ?? new Map<string, preferences.ValueType>();
      p.group.files.delete(APP);
      k.field();
      expect(k.doors.habits).assertFalse();
      expect(k.settings.fuzzy.join()).assertEqual('L_N');
      expect(k.doors.options).assertEqual('Fuzzy/L_N=True');
      const again = p.keyboard();
      again.field();
      expect(again.doors.habits).assertFalse();
      p.group.files.set(APP, held);
      p.app.put(USE_HABITS, true);
      again.field();
      expect(again.doors.habits).assertTrue();
      // an app never opened: the defaults
      const fresh = new Keyboard(new Disk(), new Disk(), []);
      fresh.field();
      expect(fresh.doors.habits).assertTrue();
    });

    it('nothing_is_learned_while_the_switch_could_not_be_set', 0, () => {
      const p = new Phone();
      const k = p.keyboard();
      expect(k.settler.learns).assertFalse();
      k.field();
      expect(k.settler.learns).assertTrue();
      p.app.put(USE_HABITS, false);
      k.doors.habitsFail = true;
      k.field();
      expect(k.settler.learns).assertFalse();
      k.doors.habitsFail = false;
      k.field();
      expect(k.doors.habits).assertFalse();
    });

    it('every_engine_opened_is_given_the_switch', 0, () => {
      const p = new Phone();
      p.app.put(USE_HABITS, false);
      const k = p.keyboard();
      k.field();
      k.reopen();
      k.field();
      expect(k.doors.habits).assertFalse();
    });

    it('an_export_then_the_clear_then_the_words_asked_after_it', 0, () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      p.add('旧');
      p.app.put(EXPORT_ASKED, 5);
      p.clear(true);
      p.add('新');
      k.field();
      expect(p.did.join()).assertEqual('export,clear all,symbols,add 新');
      expect(p.listed()).assertEqual(p.did.join());
      expect(clearStatus(p.app.read(), true).startsWith('已清空')).assertTrue();
    });

    it('a_clear_is_not_done_after_an_export_that_failed_and_can_be_asked_again', 0, () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      p.app.put(EXPORT_ASKED, 5);
      p.clear(true);
      expect(clearNotes(p.app.read(), true).length).assertEqual(1);
      k.doors.exportFails = true;
      k.field();
      k.doors.exportFails = false;
      k.field();
      p.keyboard().field();
      expect(p.did.length).assertEqual(0);
      const s = p.app.read();
      expect(exportFailed(s)).assertTrue();
      expect(clearToDo(s)).assertEqual('');
      expect(clearStatus(s, true)).assertEqual('导出没成，所以什么都没清：可以重新导出，或者再点一次清空');
      // asked before the app showed that it failed
      p.clear(false);
      k.field();
      expect(p.did.length).assertEqual(0);
      // and an export made since does not have the clear given up done
      p.app.put(EXPORT_ASKED, 6);
      k.field();
      expect(p.did.join()).assertEqual('export');
      p.app.put(EXPORT_ASKED, 7);
      k.doors.exportFails = true;
      k.field();
      expect(clearNotes(p.app.read(), true)[0].startsWith('上次导出没成')).assertTrue();
      p.clear(true, true);
      k.field();
      expect(p.did.join()).assertEqual('export,clear all,symbols');
    });

    it('a_clear_done_is_not_called_lost_before_the_notes_are_read', 0, () => {
      const p = new Phone();
      p.keyboard().field();
      p.clear(false);
      p.keyboard().field();
      p.group.files.delete(IME);
      const k = p.keyboard();
      k.doors.kept = false;
      k.field();
      k.field();
      k.field();
      expect(clearStatus(p.app.read(), true).includes('丢了')).assertFalse();
      k.doors.kept = true;
      k.field();
      expect(p.did.join()).assertEqual('clear,symbols');
      expect(clearStatus(p.app.read(), true).includes('丢了')).assertFalse();
    });

    it('an_export_and_clear_whose_marks_were_lost_keep_the_export_for_the_user', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      const before = new Map(p.group.files.get(IME) ?? new Map<string, preferences.ValueType>());
      p.app.put(EXPORT_ASKED, 5);
      p.clear(true);
      k.field();
      await written();
      const at = p.app.read().clearedAt;
      expect(at > 0).assertTrue();
      p.group.folder.set('export-5.fxlb', '');
      p.group.files.set(IME, before);
      p.keyboard().field();
      await written();
      const s = p.app.read();
      expect(p.did.join()).assertEqual('export,clear all,symbols');
      expect(s.clearedAt).assertEqual(at);
      expect(exportRemakes(s)).assertFalse();
      // a failed second one is told of as what the kept one lacks
      p.app.put(EXPORT_KEPT, JSON.stringify(exportUnsaved(s)));
      p.app.put(EXPORT_ASKED, 6);
      const later = p.keyboard();
      later.doors.exportFails = true;
      later.field();
      expect(clearNotes(p.app.read(), true)[0].startsWith('重新导出没成')).assertTrue();
    });

    it('settings_that_did_not_load_are_not_written_back_and_the_habits_stay_off', 0, async () => {
      const p = new Phone();
      p.app.put(PHRASES, 'dz,1=北京');
      p.app.put(COMMON_WORDS, '米[mi]\t糸');
      p.app.put(RARE_CHARS, 'on\t1');
      p.app.put(USE_HABITS, false);
      p.keyboard().field();
      await written();
      const held = p.group.files.get(APP) ?? new Map<string, preferences.ValueType>();
      p.group.files.delete(APP);
      const app = p.restarted();
      expect(app.read().appOk).assertFalse();
      expect(app.read().phrasesOk).assertFalse();
      let refused = 0;
      const no = (): void => {
        refused++;
      };
      await app.put(WORDS_ASKED, '2').catch(no);
      await app.put(PHRASES, 'a,1=甲').catch(no);
      expect(refused).assertEqual(2);
      expect(p.group.files.has(APP)).assertFalse();
      expect(p.group.folder.get('host/pinyin/customphrase')).assertEqual('dz,1=北京');
      const k = p.keyboard();
      k.field();
      expect(k.doors.habits).assertFalse();
      // only for a moment: all there again, and restarting it does nothing
      p.group.files.set(APP, held);
      await app.restart();
      await app.put(HAPTIC, 'Enabled');
      expect(app.read().phrases).assertEqual('dz,1=北京');
      expect(app.read().useHabits).assertFalse();
      expect(app.read().wordsAsked).assertEqual('1');
      // gone for good: begun anew as the user says
      p.group.files.delete(APP);
      const later = p.restarted();
      p.group.folder.set('export-8.fxlb', '');
      await later.restart();
      await later.put(WORDS_ASKED, '3');
      const kept = later.read();
      expect([kept.phrases, kept.commonWords, kept.rareChars].join()).assertEqual('dz,1=北京,米[mi]\t糸,on\t1');
      // an export not saved, which may be all there is of what a clear took
      expect(exportUnsaved(kept)?.id).assertEqual(8);
      const anew = p.keyboard();
      anew.field();
      expect(anew.doors.habits).assertFalse();
      expect([anew.doors.phrases, anew.doors.commonWords, anew.doors.rareChars].join()).assertEqual('dz,1=北京,米[mi]\t糸,on\t1');
    });

    it('both_files_reading_empty_are_not_read', 0, () => {
      const p = new Phone();
      p.app.put(USE_HABITS, false);
      p.keyboard().field();
      p.group.files.clear();
      const k = p.keyboard();
      k.field();
      expect(k.doors.habits).assertFalse();
      // nor where the note of what was read does not read
      const other = new Keyboard(new Disk(), new Disk(), []);
      other.own.unreadableData = ['settings-seen.json'];
      other.field();
      expect(other.doors.habits).assertFalse();
    });

    it('a_file_loading_midway_through_a_read_is_not_read_in_part', 0, () => {
      const p = new Phone();
      p.app.put(USE_HABITS, false);
      p.keyboard().field();
      const k = p.keyboard();
      k.side.lateKeys = 1;
      k.field();
      expect(k.doors.habits).assertFalse();
      k.field();
      expect(k.settings.appOk).assertTrue();
    });

    it('words_wait_for_a_clear_of_all_not_done_yet', 0, () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      p.clear(true);
      p.add('新');
      k.doors.clearFails = true;
      k.field();
      expect(p.did.length).assertEqual(0);
      k.doors.clearFails = false;
      k.field();
      expect(p.did.join()).assertEqual('clear all,symbols,add 新');
    });

    it('a_clear_done_after_the_lists_were_answered_lists_them_again', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      p.clear(false);
      k.doors.clearFails = true;
      k.field();
      await written();
      expect(p.app.read().wordsAnswered).assertEqual(p.app.read().wordsAsked);
      k.doors.clearFails = false;
      // the directory not found at the field that clears: at the next
      k.side.dataFound = false;
      k.field();
      await written();
      expect(p.did.join()).assertEqual('clear,symbols');
      k.side.dataFound = true;
      k.field();
      await written();
      expect(p.listed()).assertEqual('clear,symbols');
    });

    it('a_request_done_is_not_done_again_though_the_keyboards_preferences_are_lost', 0, async () => {
      const p = new Phone();
      // asked before the keyboard listed anything: its generation is 0
      p.clear(false);
      p.add('我们');
      p.keyboard().field();
      expect(p.did.join()).assertEqual('clear,symbols,add 我们');
      await written();
      p.group.files.delete(IME);
      const lost = p.keyboard();
      lost.field();
      // not written over while it may only not load
      expect(p.group.files.has(IME)).assertFalse();
      lost.field();
      lost.field();
      expect(p.did.join()).assertEqual('clear,symbols,add 我们');
      // and the app's pages have them done
      const s = p.app.read();
      expect(clearToDo(s)).assertEqual('');
      expect(s.wordsDone).assertEqual(opsOf(s.wordOps)[0].id);
      p.clear(false);
      p.add('你们');
      p.keyboard().field();
      expect(p.did.join()).assertEqual('clear,symbols,add 我们,clear,symbols,add 你们');
    });

    it('done_marks_not_written_are_written_at_a_later_field_and_not_read_do_nothing', 0, () => {
      const p = new Phone();
      p.clear(false);
      const k = p.keyboard();
      k.own.unwritableData = ['requests-done.json'];
      k.field();
      expect(p.sandbox.folder.has('requests-done.json')).assertFalse();
      k.own.unwritableData = [];
      k.field();
      expect(p.sandbox.folder.has('requests-done.json')).assertTrue();
      p.group.files.delete(IME);
      const later = p.keyboard();
      later.own.unreadableData = ['requests-done.json'];
      later.field();
      later.field();
      later.field();
      later.own.unreadableData = [];
      later.field();
      expect(p.did.join()).assertEqual('clear,symbols');
    });

    it('an_engine_that_keeps_nothing_does_no_request', 0, () => {
      const p = new Phone();
      p.clear(false);
      p.add('新');
      const k = p.keyboard();
      k.doors.kept = false;
      k.field();
      expect(p.did.length).assertEqual(0);
      expect(clearStatus(p.app.read(), true)).assertEqual('现在还清不了：先解锁手机，下次打开键盘时再试');
    });

    it('an_import_not_all_saved_is_listed_by_an_engine_opened_anew', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      const ask: ImportAsk = { id: 5, name: '表.txt', words: 1 };
      p.app.put(IMPORT_ASKED, JSON.stringify(ask));
      k.doors.outcome = 'unsaved';
      k.field();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped,reopened');
      expect(p.listed()).assertEqual(p.did.join());
      expect(importStatus(p.app.read())).assertEqual('表.txt：没全存下：腾出空间，再导入一次');
    });

    // the engine that has the word in memory would not write it when asked again
    it('a_word_the_disk_refused_is_said_so_and_an_engine_opened_anew_once', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      p.add('新');
      k.doors.fullDisk = true;
      k.field();
      await written();
      expect(p.did.join()).assertEqual('add 新,reopened');
      const s = p.app.read();
      expect(opsMissed(opsOf(s.wordOps), s.wordsDone, s.wordResults).join()).assertEqual('「新」没全存下：腾出空间，再试一次');
      k.doors.fullDisk = true;
      k.field();
      await written();
      expect(p.did.join()).assertEqual('add 新,reopened');
    });

    it('the_engine_is_opened_anew_only_once_nothing_is_being_typed', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      p.add('新');
      k.doors.fullDisk = true;
      k.typing = true;
      k.field();
      await written();
      k.field();
      await written();
      expect(p.did.join()).assertEqual('add 新');
      k.typing = false;
      k.field();
      await written();
      expect(p.did.join()).assertEqual('add 新,reopened');
      expect(p.listed()).assertEqual('add 新,reopened');
      k.field();
      await written();
      expect(p.did.join()).assertEqual('add 新,reopened');
    });

    it('common_words_reach_the_engine_and_those_that_do_not_read_stay_as_they_were', 0, async () => {
      const p = new Phone();
      p.app.put(PHRASES, 'dz,1=北京');
      p.app.put(COMMON_WORDS, '米字旁[mi\'zi\'pang]\t米');
      const k = p.keyboard();
      k.field();
      expect(k.doors.commonWords).assertEqual('米字旁[mi\'zi\'pang]\t米');
      expect(k.doors.phrases).assertEqual('dz,1=北京');
      // the file removed from outside: the next change of the phrases leaves the words, and the page may begin it anew
      p.app.put(COMMON_WORDS, 'x');
      p.group.folder.delete('host/pinyin/commonwords.txt');
      p.app.put(PHRASES, '');
      k.field();
      expect(k.doors.phrases).assertEqual('');
      expect(k.doors.commonWords).assertEqual('米字旁[mi\'zi\'pang]\t米');
      const lost = p.restarted();
      expect(lost.read().commonWordsGone).assertTrue();
      await lost.restartText(COMMON_WORDS);
      expect(lost.read().commonWordsOk).assertTrue();
      k.field();
      expect(k.doors.commonWords).assertEqual('');
    });

    it('rare_characters_reach_the_engine_and_a_file_that_does_not_read_changes_nothing', 0, async () => {
      const p = new Phone();
      p.app.put(RARE_CHARS, 'on\t1');
      const k = p.keyboard();
      k.field();
      expect(k.doors.rareChars).assertEqual('on\t1');
      p.app.put(RARE_CHARS, 'on\t0');
      p.group.folder.delete('host/pinyin/rarechars.txt');
      p.app.put(PHRASES, 'dz,1=北京');
      k.field();
      expect(k.doors.phrases).assertEqual('dz,1=北京');
      expect(k.doors.rareChars).assertEqual('on\t1');
      const lost = p.restarted();
      expect(lost.read().rareCharsOk).assertFalse();
      expect(lost.read().rareCharsGone).assertTrue();
      await lost.restartText(RARE_CHARS);
      k.field();
      expect(k.doors.rareChars).assertEqual('');
    });

    it('an_import_drops_what_is_typed_and_lists_again', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      const ask: ImportAsk = { id: 5, name: '表.txt', words: 1 };
      p.app.put(IMPORT_ASKED, JSON.stringify(ask));
      k.field();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped');
      expect(p.listed()).assertEqual('import,typed dropped');
    });

    // @Uat("WD-138")
    it('a_key_typed_while_an_import_is_begun_puts_it_off', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      importing(p, '甲.txt');
      k.field();
      // its mark on the way to the disk
      k.typing = true;
      await written();
      expect(p.did.join()).assertEqual('');
      expect(k.waiting.length).assertEqual(1);
      k.passed();
      expect(k.waiting.length).assertEqual(1);
      k.typing = false;
      k.passed();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped');
      expect(importStatus(p.app.read()).startsWith('甲.txt：导入完成')).assertTrue();
    });

    // @Uat("WD-138")
    it('an_import_put_off_in_a_field_begun_as_its_mark_was_written_is_done', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      importing(p, '甲.txt');
      k.field();
      // it reads the mark
      k.field();
      k.typing = true;
      await written();
      expect(p.did.join()).assertEqual('');
      k.typing = false;
      k.passed();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped');
      expect(importStatus(p.app.read()).startsWith('甲.txt：导入完成')).assertTrue();
    });

    // @Uat("WD-138")
    it('a_key_typed_as_an_import_ends_is_kept_and_the_next_waits', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      importing(p, '甲.txt', '乙.txt');
      // once the import is over, before its end is on the disk
      k.dropped = () => {
        k.typing = true;
      };
      k.field();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped');
      k.dropped = () => {};
      k.typing = false;
      k.passed();
      await written();
      k.passed();
      expect(p.did.join()).assertEqual('import,typed dropped,import,typed dropped');
      expect(p.listed()).assertEqual(p.did.join());
    });

    it('imports_asked_for_one_after_another_are_all_done_at_the_next_field', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      const asked = importing(p, '甲.txt', '乙.txt');
      k.field();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped,import,typed dropped');
      expect(p.listed()).assertEqual(p.did.join());
      expect(importsToDo(p.app.read()).length).assertEqual(0);
      expect(importStatus(p.app.read()).split('\n').filter((l: string) => l.includes('导入完成')).length).assertEqual(asked);
      k.field();
      p.keyboard().field();
      await written();
      expect(p.did.filter((d: string) => d === 'import').length).assertEqual(2);
    });

    it('a_backup_waiting_behind_a_word_list_is_dropped_by_a_clear_and_the_list_imported', 0, async () => {
      for (const listFirst of [true, false]) {
        const p = new Phone();
        p.keyboard().field();
        await written();
        queueing(p, listFirst);
        p.clear(false);
        const k = p.keyboard();
        k.field();
        await written();
        k.field();
        await written();
        expect(p.did.join()).assertEqual('clear,symbols,import,typed dropped');
      }
    });

    it('a_clear_asked_while_an_import_is_begun_or_done_lets_none_after_it_in_first', 0, async () => {
      // begun, its mark still on its way to the disk as a field clears: it is let go
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      queueing(p, false);
      k.field();
      p.clear(true);
      k.field();
      await written();
      k.field();
      await written();
      expect(p.did.join()).assertEqual('clear all,symbols');
      // the list being imported as the user clears: it is done, the backup behind it is not, and the clear comes after
      const q = new Phone();
      const later = q.keyboard();
      later.field();
      await written();
      queueing(q, true);
      later.doors.importing = () => q.clear(false);
      later.field();
      await written();
      expect(q.did.join()).assertEqual('import,typed dropped');
      later.field();
      await written();
      expect(q.did.join()).assertEqual('import,typed dropped,clear,symbols');
    });

    it('a_word_list_asked_for_after_a_clear_is_there_at_the_end', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      importing(p, '甲.txt');
      k.doors.importing = () => {
        k.doors.importing = () => {};
        p.clear(true);
        p.app.put(IMPORT_ASKED, importAskedToo(p.app.read(), { id: 9, name: '乙.txt', words: 1 }));
      };
      k.field();
      await written();
      k.field();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped,clear all,symbols,import,typed dropped');
      expect(importStatus(p.app.read()).startsWith('乙.txt：导入完成')).assertTrue();
    });

    it('a_backup_let_go_by_a_plain_clear_leaves_the_mark_of_the_list_begun_after_it', 0, async () => {
      const p = new Phone();
      const k = p.keyboard();
      k.field();
      await written();
      queueing(p, false);
      k.field();
      p.clear(false);
      k.field();
      await written();
      expect(p.did.join()).assertEqual('clear,symbols,import,typed dropped');
      expect(p.app.read().importTried).assertEqual(5);
    });

    it('an_import_that_ended_the_keyboard_leaves_the_next_to_be_done', 0, async () => {
      const p = new Phone();
      importing(p, '甲.txt', '乙.txt');
      const k = p.keyboard();
      k.mail.store.put(IMPORT_TRIED, 5);
      k.field();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped');
      const said = importStatus(p.app.read()).split('\n');
      expect(said[0]).assertEqual('甲.txt：没导入完：键盘中途停了，可以再导入一次');
      expect(said[1].startsWith('乙.txt：导入完成')).assertTrue();
    });

    it('after_an_import_not_all_saved_the_next_waits_for_an_engine_opened_anew', 0, async () => {
      const p = new Phone();
      importing(p, '甲.txt', '乙.txt');
      const k = p.keyboard();
      k.doors.outcome = 'unsaved';
      // typed as it ends: another engine would take that with it
      k.dropped = () => {
        k.typing = true;
      };
      k.field();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped');
      k.typing = false;
      k.field();
      await written();
      expect(p.did.join()).assertEqual('import,typed dropped,reopened,import,typed dropped');
      const said = importStatus(p.app.read()).split('\n');
      expect(said[0]).assertEqual('甲.txt：没全存下：腾出空间，再导入一次');
      expect(said[1].startsWith('乙.txt：导入完成')).assertTrue();
    });

    it('a_backup_restored_is_not_restored_again_though_the_keyboards_preferences_are_lost', 0, async () => {
      const p = new Phone();
      const s = p.app.read();
      p.app.put(BACKUP_ASK, askedAgain(askOf(s.backupAsk), answerOf(s.backupAnswer), { id: 0, op: RESTORE, name: 'b1' }, Date.now()));
      p.keyboard().field();
      await written();
      p.group.files.delete(IME);
      const lost = p.keyboard();
      lost.field();
      lost.field();
      lost.field();
      await written();
      expect(p.did.filter((d: string) => d === 'restore b1').length).assertEqual(1);
      // the list is made again, and nothing waits
      const after = p.app.read();
      expect(answerOf(after.backupAnswer).backups.length).assertEqual(1);
      expect(opsLeft(askOf(after.backupAsk), answerOf(after.backupAnswer)).length).assertEqual(0);
    });
  });
}
