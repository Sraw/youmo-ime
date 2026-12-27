// What a field's start gives the open engine and does of what the app's pages asked, apart from Typing.ets so it loads
// where the engine's library does not (unit tests).
import { hilog } from '@kit.PerformanceAnalysisKit';
import { noFile } from './Files';
import { CLEAR_DONE, CLEARED_AT, Settings, SettingsStore } from './Settings';
import { clearGivenUp, clearLearnedFor, clearsAll, clearToDo } from './ClearLearned';
import { DataFiles } from './SettingsFiles';
import {
  exportFailed, exportFor, exportToDo, FileDoors, ImportAsk, importResult, Imports, importsAsked, importToDo, MailPut
} from './WordFiles';
import { anyUnsaved, opsOf, opsToDo, undoKept, WORD_RESULTS, WordDoors, WORDS_ANSWERED, WORDS_DONE, wordsAnswerPut } from './Words';
import { answerOf, BACKUP_ANSWER, BackupDoors, backupsAnswer } from './KeptBackups';

const DOMAIN = 0x5970;
const TAG = 'youmo';
const DONE_FILE = 'requests-done.json';
// the lists asked for with nothing to do first: the keyboard shows before them, 20,000 words being some frames' work
const LIST_MS = 600;

// the keyboard's engine (libyoumo_ohos.so's Engine)
export interface SettleDoors extends WordDoors, FileDoors, BackupDoors {
  // every setting of the engine's that is not its default, each its key and value
  setOptions(options: string[][]): void;
  setAdditions(phrases: string, commonWords: string, rareChars: string): void;
  setUseHabits(on: boolean): void;
  // false: the learning would not open
  clearLearned(all: boolean): boolean;
}

// the keyboard around it: [live] whether the engine is still the open one, [settings] as last read
export interface SettleHost {
  live: () => boolean;
  // nothing being typed, written or held, which another engine would lose
  idle: () => boolean;
  settings: () => Settings;
  dropTyped: () => void;
  clearSymbols: () => void;
  // this engine closed and another opened and settled
  reopen: () => void;
  // [f] on this thread in [ms]
  later: (f: () => void, ms: number) => void;
}

// the last clear, word request and backup request done, in a file beside the learning they were done to: the keyboard's
// preferences are flushed later, and one lost or put back to an older copy would have them done again
export class DoneNotes {
  private readonly files: DataFiles;
  private loaded: boolean = false;
  clear: string = '';
  clearedAt: number = 0;
  words: number = 0;
  // 学习备份's (BackupAnswer.done)
  backups: number = 0;
  // Settings.wordsUndo: in the one write with the mark of its removal
  undo: string = '';
  // as the file has it
  private undoWritten: string = '';

  constructor(files: DataFiles) {
    this.files = files;
  }

  // throws where the file is there but does not read
  load(): void {
    if (this.loaded) {
      return;
    }
    let text = '';
    try {
      text = this.files.read(DONE_FILE);
    } catch (e) {
      if (!noFile(e as Error, () => this.files.probe())) {
        throw e as Error;
      }
    }
    try {
      const read = JSON.parse(text.length > 0 ? text : '{}') as Record<string, Object>;
      this.clear = typeof read['clear'] === 'string' ? read['clear'] as string : '';
      this.clearedAt = typeof read['clearedAt'] === 'number' ? read['clearedAt'] as number : 0;
      this.words = typeof read['words'] === 'number' ? read['words'] as number : 0;
      this.backups = typeof read['backups'] === 'number' ? read['backups'] as number : 0;
      this.undo = typeof read['undo'] === 'string' ? read['undo'] as string : '';
      this.undoWritten = this.undo;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'requests done: %{public}s', (e as Error).message);
    }
    this.loaded = true;
  }

  // what [s] holds as done; one not written is tried again at the next field. The words of an undo that can no longer be
  // asked for are not kept on the disk; one the disk refused may be asked for till the next removal or a clear
  save(s: Settings): void {
    const clear = s.clearDone.length > 0 ? s.clearDone : this.clear;
    const words = Math.max(s.wordsDone, this.words);
    const backups = Math.max(answerOf(s.backupAnswer).done, this.backups);
    const undo = undoKept(s, Date.now());
    if (!this.loaded || (clear === this.clear && words === this.words && backups === this.backups && undo === this.undoWritten)) {
      return;
    }
    // kept for this run where it is not written
    this.undo = undo;
    try {
      const clearedAt = Math.max(s.clearedAt, this.clearedAt);
      const done: Record<string, string | number> = {
        'clear': clear, 'clearedAt': clearedAt, 'words': words, 'backups': backups, 'undo': this.undo
      };
      this.files.write(DONE_FILE, JSON.stringify(done));
      this.clear = clear;
      this.clearedAt = clearedAt;
      this.words = words;
      this.backups = backups;
      this.undoWritten = undo;
    } catch (e) {
      hilog.error(DOMAIN, TAG, 'requests done: %{public}s', (e as Error).message);
    }
  }
}

// where the app's requests are and what was done of them
export class Mailbox {
  readonly store: SettingsStore;
  readonly notes: DoneNotes;

  constructor(store: SettingsStore, notes: DoneNotes) {
    this.store = store;
    this.notes = notes;
  }
}

function failed(what: string): (e: Error) => void {
  return (e: Error) => {
    hilog.error(DOMAIN, TAG, '%{public}s: %{public}s', what, e.message);
  };
}

function tried(what: string, f: () => void): boolean {
  try {
    f();
    return true;
  } catch (e) {
    failed(what)(e as Error);
    return false;
  }
}

// one for each engine opened, so what it was given goes with it
export class Settler {
  private readonly doors: SettleDoors;
  private readonly host: SettleHost;
  private readonly imports: Imports;
  // what the engine has: undefined not known
  private options: string | undefined = undefined;
  private phrases: string = '';
  private commonWords: string = '';
  private rareChars: string = '';
  private habits: boolean | undefined = undefined;
  private autoBackup: boolean | undefined = undefined;
  // it has what the disk refused, and another is to be opened
  private inMemory: boolean = false;
  // the lists, an import wait for LIST_MS to pass
  private listing: boolean = false;
  private importing: boolean = false;

  constructor(doors: SettleDoors, host: SettleHost, imports: Imports) {
    this.doors = doors;
    this.host = host;
    this.imports = imports;
  }

  // false while the engine may not have 用我的输入习惯 as it is; with the switch off the engine itself does not learn
  get learns(): boolean {
    return this.habits !== undefined;
  }

  settle(mail: Mailbox | undefined): void {
    const s = this.host.settings();
    // before anything that can end this early: an engine opens with the habits on, and settings not read have them off
    if (s.useHabits !== this.habits) {
      this.habits = undefined;
      tried('habits', () => {
        this.doors.setUseHabits(s.useHabits);
        this.habits = s.useHabits;
      });
    }
    if (!s.appOk) {
      return;
    }
    if (s.autoBackup !== this.autoBackup) {
      tried('auto backup', () => {
        this.doors.setAutoBackup(s.autoBackup);
        this.autoBackup = s.autoBackup;
      });
    }
    const options = JSON.stringify(s.engineOptions());
    if (options !== this.options) {
      tried('settings', () => {
        this.doors.setOptions(s.engineOptions());
        this.options = options;
      });
    }
    // one that did not read stays as the engine has it
    const phrases = s.phrasesOk ? s.phrases : this.phrases;
    const common = s.commonWordsOk ? s.commonWords : this.commonWords;
    const rare = s.rareCharsOk ? s.rareChars : this.rareChars;
    if (phrases !== this.phrases || common !== this.commonWords || rare !== this.rareChars) {
      tried('additions', () => {
        this.doors.setAdditions(phrases, common, rare);
        this.phrases = phrases;
        this.commonWords = common;
        this.rareChars = rare;
      });
    }
    // the done marks not read: what was done would be done again
    if (mail !== undefined && s.imeOk && tried('requests done', () => this.restoreDone(s, mail))) {
      if (this.inMemory && this.hasOnDiskAlone(mail)) {
        return;
      }
      tried('requests', () => this.requests(s, mail));
    }
  }

  // the marks the preferences lost, from the notes
  private restoreDone(s: Settings, mail: Mailbox): void {
    if (!this.doors.keeps()) {
      return;
    }
    mail.notes.load();
    s.wordsUndo = mail.notes.undo;
    if (mail.notes.clear.length > 0 && clearToDo(s) === mail.notes.clear) {
      s.clearDone = mail.notes.clear;
      mail.store.put(CLEAR_DONE, s.clearDone).catch(failed('cleared'));
    }
    if (s.clearedAt < mail.notes.clearedAt) {
      s.clearedAt = mail.notes.clearedAt;
      mail.store.put(CLEARED_AT, s.clearedAt).catch(failed('cleared'));
    }
    if (s.wordsDone < mail.notes.words) {
      s.wordsDone = mail.notes.words;
      mail.store.put(WORDS_DONE, s.wordsDone).catch(failed('words'));
    }
    const answer = answerOf(s.backupAnswer);
    if (answer.done < mail.notes.backups) {
      answer.done = mail.notes.backups;
      s.backupAnswer = JSON.stringify(answer);
      mail.store.put(BACKUP_ANSWER, s.backupAnswer).catch(failed('backups'));
    }
    mail.notes.save(s);
  }

  private requests(s: Settings, mail: Mailbox): void {
    const store = mail.store;
    const put: MailPut = (key: string, value: string | number) => store.put(key, value);
    // before a clear: the user exported to keep what it takes. A clear waits with an export that cannot be made yet
    if (store.dataReady) {
      exportFor(this.doors, s, store.mailFiles, Date.now(), put).catch(failed('word files'));
    }
    if (exportToDo(s)) {
      return;
    }
    // before the words: 全部清空 dropped those asked before it, and the lists are then as it left them
    // not after one that failed, which the user is told of first
    const cleared = exportFailed(s) ? clearGivenUp(s, 'export') :
      clearLearnedFor(s, () => this.doors.keeps(), (all: boolean) => this.clearLearned(all), Date.now());
    mail.notes.save(s);
    for (const w of cleared) {
      store.put(w[0], w[1]).catch(failed('cleared'));
    }
    // one still to do would take the words asked after it
    if (clearsAll(clearToDo(s))) {
      return;
    }
    this.backups(s, mail);
    this.words(s, mail, put);
    if (store.dataReady) {
      this.importNext(s, mail, put);
    }
  }

  // the first import waiting, then those after it, each with the engine and the lists as the one before left them; none
  // while something is typed, which goes with the engine's sessions
  private importNext(s: Settings, mail: Mailbox, put: MailPut): void {
    const store = mail.store;
    const first = importToDo(s)?.id;
    if (first === undefined) {
      return;
    }
    if (!this.host.idle()) {
      this.importLater(mail, put);
      return;
    }
    let typed = false;
    // dropped by a clear while its mark is written, it is not to come in after that
    const wanted = (): boolean => {
      typed = !this.host.idle();
      return !typed && this.host.live() && importsAsked(this.host.settings()).some((a: ImportAsk) => a.id === first);
    };
    // the candidates of before it at once: a key typed while its end is written is the next word's
    const dropped = (): void => this.host.dropTyped();
    this.imports.run(this.doors, s, store.mailFiles, wanted, put, dropped).then((changed: boolean) => {
      if (!this.host.live()) {
        return;
      }
      const now = this.host.settings();
      if (changed) {
        if (importResult(s)?.done.outcome === 'unsaved' && this.hasOnDiskAlone(mail)) {
          return;
        }
        now.wordsAnswered = '';
        store.put(WORDS_ANSWERED, '').catch(failed('words'));
      }
      // a field begun meanwhile may not have read the marks of what was done
      if (importToDo(s)?.id !== first) {
        now.importTried = s.importTried;
        now.importDone = s.importDone;
      }
      if (!now.imeOk) {
        return;
      }
      // the lists as it left them
      if (changed && this.host.idle()) {
        this.words(now, mail, put);
      } else if (changed) {
        this.listLater(mail, put);
      }
      if (this.clearedSince(now, mail)) {
        return;
      }
      // the same one still there is another call's, or for a later field; one not all on the disk waits for another engine
      if (!this.inMemory && importToDo(now) !== undefined && importToDo(now)?.id !== first) {
        this.importNext(now, mail, put);
      }
    }).catch((e: Error) => {
      // a field begun as the mark was written has it: the import would be taken for one that ended the keyboard
      const now = this.host.settings();
      if (now.importTried === first) {
        now.importTried = s.importTried;
      }
      if (typed) {
        this.importLater(mail, put);
      } else {
        failed('word files')(e);
      }
    });
  }

  // the app may have cleared meanwhile, which drops the imports it would undo: those left in [s] are for after it
  private clearedSince(s: Settings, mail: Mailbox): boolean {
    const fresh = mail.store.read();
    if (!fresh.appOk) {
      return false;
    }
    if (clearToDo(fresh).length > 0) {
      return true;
    }
    s.importAsked = fresh.importAsked;
    return false;
  }

  private importLater(mail: Mailbox, put: MailPut): void {
    if (this.importing) {
      return;
    }
    this.importing = true;
    this.host.later(() => {
      this.importing = false;
      const s = this.host.settings();
      // asked again at the next field; an export not done yet, or an engine to be opened anew, goes before it
      if (!this.host.live() || !s.appOk || !s.imeOk || this.inMemory || exportToDo(s)) {
        return;
      }
      if (!this.host.idle()) {
        this.importLater(mail, put);
      } else if (!this.clearedSince(s, mail)) {
        this.importNext(s, mail, put);
      }
    }, LIST_MS);
  }

  // another engine: this one has the word already, so asking for it again would not write it. The op stays marked done,
  // or a disk still full would open one after another. False mid-word, whose code it would lose: asked at the next field
  private hasOnDiskAlone(mail: Mailbox): boolean {
    this.inMemory = !this.host.idle();
    if (this.inMemory) {
      return false;
    }
    this.host.settings().wordsAnswered = '';
    mail.store.put(WORDS_ANSWERED, '').catch(failed('words'));
    this.host.reopen();
    return true;
  }

  // 学习备份's requests, before the words so their lists are of what a restore left
  private backups(s: Settings, mail: Mailbox): void {
    const done = backupsAnswer(this.doors, s.backupAsk, s.backupAnswer, Date.now());
    if (done === undefined) {
      return;
    }
    s.backupAnswer = done.answer;
    mail.notes.save(s);
    mail.store.put(BACKUP_ANSWER, done.answer).catch(failed('backups'));
    if (!done.changed) {
      return;
    }
    // what was typed went with the engine's sessions; the lists listed again
    this.host.dropTyped();
    s.wordsAnswered = '';
    mail.store.put(WORDS_ANSWERED, '').catch(failed('words'));
  }

  // the symbol panel's recently used go with what was learned, as Android's pickers'
  private clearLearned(all: boolean): boolean {
    const cleared = this.doors.clearLearned(all);
    if (cleared) {
      this.host.clearSymbols();
    }
    return cleared;
  }

  // what was asked of the words done now, with the lists as it left them; the lists alone once the keyboard shows, but at
  // once where those written are of before a clear, a restore or an import, or there are none
  private words(s: Settings, mail: Mailbox, put: MailPut): void {
    if (opsToDo(opsOf(s.wordOps), s.wordsDone).length > 0 || (s.wordsAnswered === '' && s.wordsAsked !== '')) {
      this.wordsNow(s, mail, put);
    } else if (s.wordsAsked !== s.wordsAnswered) {
      this.listLater(mail, put);
    }
  }

  private listLater(mail: Mailbox, put: MailPut): void {
    if (this.listing) {
      return;
    }
    this.listing = true;
    this.host.later(() => {
      this.listing = false;
      const s = this.host.settings();
      // asked again at the next field; a clear or an export not done yet goes before the lists
      if (!this.host.live() || !s.appOk || !s.imeOk || exportToDo(s) || clearsAll(clearToDo(s))) {
        return;
      }
      if (this.host.idle()) {
        this.wordsNow(s, mail, put);
      } else {
        this.listLater(mail, put);
      }
    }, LIST_MS);
  }

  private wordsNow(s: Settings, mail: Mailbox, put: MailPut): void {
    let unsaved = false;
    const noting: MailPut = (key: string, value: string | number) => {
      unsaved = unsaved || (key === WORD_RESULTS && anyUnsaved(String(value)));
      return put(key, value);
    };
    tried('words', () => {
      const noted = () => mail.notes.save(s);
      wordsAnswerPut(this.doors, s, Date.now(), mail.store.dataReady, noting, noted).catch(failed('words')).then(() => {
        if (unsaved && this.host.live()) {
          this.hasOnDiskAlone(mail);
        }
      });
    });
  }
}
