import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { Settings } from '../main/ets/common/Settings';
import { clearAsk, clearNotes } from '../main/ets/common/ClearLearned';
import {
  batchDetail, EXPORT_ASKED, EXPORT_DONE, EXPORT_KEPT, exportAgain, exportAnswer, Exported, exportFor, exportFound, exportLet, exportName, ExportQuestion, exportQuestion, exportReady, exportRemakes, exportResult, ExportResult, exportSaid, exportStatus,
  exportToDo, exportUnsaved, FileDoors, FileMail, IMPORT_ASKED, LET_GO, MAKE, REMAKE, SAVE,
  IMPORT_DONE, IMPORT_TRIED, ImportAsk, importAskedToo, importConfirm, ImportCounts, importResult, Imports, importsAsked, importsToDo, importStatus, importToDo, listDescribed, MailFiles,
  nextId, PickedFile, PickedList, refusedSaid, strayFiles, sweepFiles
} from '../main/ets/common/WordFiles';
import { noSync } from '../main/ets/common/Files';
import { BLOCKED, listsOf, WordDoors, WordMail, WordPut, WordsGone, WordRow, ItemRow, ImportBatch, EnglishRow, WordOp, WORDS, wordsAnswer } from '../main/ets/common/Words';

class Doors implements FileDoors, MailFiles, WordDoors {
  kept: boolean = true;
  throws: boolean = false;
  empty: boolean = false;
  calls: string[] = [];
  there: string[] = [];
  outcome: string = 'words';
  dropped: number = 0;
  keeps(): boolean {
    return this.kept;
  }
  refused(): number {
    return 0;
  }
  exportWords(to: string): Exported {
    this.calls.push(`export ${to}`);
    if (this.throws) {
      throw new Error('disk full');
    }
    return { install: '77', empty: this.empty };
  }
  importPrepared(from: string, name: string, words: number | undefined): ImportCounts {
    this.calls.push(`import ${from} ${name} ${words}`);
    if (this.throws) {
      throw new Error('cut short');
    }
    return { outcome: this.outcome, imported: 2, added: 1, blocked: 0, unread: 3, dropped: this.dropped };
  }
  path(name: string): string {
    return `/d/${name}`;
  }
  remove(name: string): void {
    this.calls.push(`remove ${name}`);
  }
  list(): string[] {
    return this.there;
  }
  putWord(text: string, pinyin: string, block: boolean): WordPut {
    return { outcome: 'put' };
  }
  removeWords(kind: string, rows: WordRow[]): WordsGone {
    return { count: 0 };
  }
  undoRemoval(undo: string): string {
    return 'gone';
  }
  editWord(kind: string, word: WordRow, text: string, pinyin: string): WordPut {
    return { outcome: 'invalid' };
  }
  userWords(kind: string): WordRow[] {
    return [];
  }
  listItems(list: string): ItemRow[] {
    return [];
  }
  removeItems(list: string, items: ItemRow[]): number {
    return 0;
  }
  importBatches(): ImportBatch[] {
    return [{ id: 3, file: '表.txt', day: 1, left: 2 }];
  }
  dropImport(batch: ImportBatch): number {
    this.calls.push(`drop ${batch.id} ${batch.file}`);
    return batch.left;
  }
  englishWords(): EnglishRow[] {
    return [];
  }
  addEnglishWord(text: string): boolean {
    this.calls.push(`add_english:${text}`);
    return text !== '你';
  }
  forgetEnglishWords(texts: string[]): WordsGone {
    this.calls.push(`forget_english:${texts.join()}`);
    return { count: texts.length, undo: `english ${texts.join()}` };
  }
  restoreEnglishCorrection(texts: string[]): void {
    this.calls.push(`restore_english:${texts.join()}`);
  }
}

class Puts {
  written: string[] = [];
  readonly put = (key: string, value: string | number): Promise<void> => {
    this.written.push(key === IMPORT_TRIED ? `${key} ${value}` : key);
    return Promise.resolve();
  };
}

function mail(id: number, words: number): FileMail {
  return {
    importAsked: id === 0 ? '' : JSON.stringify({ id: id, name: '表.txt', words: words }), importTried: 0, importDone: '', exportAsked: 0,
    exportKept: '', exportDone: '', clearedAt: 0
  };
}

function picked(outcome: string, reason: string): PickedFile {
  return { outcome: outcome, reason: reason, message: 'why', made: 0, install: '', words: 0 };
}

const YES = (): boolean => true;

export default function wordFilesTest() {
  describe('wordFiles', () => {
    it('anImportIsMarkedBegunBeforeItStartsAndDoneOnce', 0, async () => {
      const d = new Doors();
      const p = new Puts();
      const m = mail(5, 2);
      const imports = new Imports();
      const first = imports.run(d, m, d, YES, p.put);
      // a second field while the mark is written
      expect(await imports.run(d, m, d, YES, p.put)).assertFalse();
      expect(await first).assertTrue();
      expect(p.written.join()).assertEqual(`${IMPORT_TRIED} 5,${IMPORT_DONE}`);
      expect(d.calls.join()).assertEqual('import /d/import-5 表.txt 2,remove import-5');
      expect(importToDo(m)).assertUndefined();
      expect(importStatus(m)).assertEqual('表.txt：导入完成：导入 2 个词，添加 1 个，屏蔽 0 个，3 行没能读懂');
      expect(await imports.run(d, m, d, YES, p.put)).assertFalse();
      expect(d.calls.length).assertEqual(2);
    });

    it('aBackupsWordsPastTheMemoryAreSaid', 0, async () => {
      const said = async (outcome: string, dropped: number): Promise<string> => {
        const d = new Doors();
        d.outcome = outcome;
        d.dropped = dropped;
        const m = mail(5, -1);
        // the engine has it, and what was typed went with its sessions
        expect(await new Imports().run(d, m, d, YES, new Puts().put)).assertTrue();
        return importStatus(m);
      };
      expect(await said('restored', 0)).assertEqual('表.txt：已恢复');
      expect(await said('restored', 3)).assertEqual('表.txt：已恢复；备份里导入的词太多，键盘的内存放不下，其中 3 个没有并进来');
      expect(await said('undropped', 0)).assertContain('没能撤掉');
    });

    it('anImportThatEndedTheKeyboardIsNotBegunAgain', 0, async () => {
      const d = new Doors();
      const m = mail(5, -1);
      m.importTried = 5;
      expect(await new Imports().run(d, m, d, YES, new Puts().put)).assertFalse();
      expect(d.calls.join()).assertEqual('remove import-5');
      expect(importResult(m)?.done.outcome).assertEqual('stopped');
    });

    it('anImportsFileGoesThoughItsMarkIsNotWrittenSoItIsNotImportedAgain', 0, async () => {
      const d = new Doors();
      // and its words are listed
      expect(await new Imports().run(d, mail(5, 2), d, YES, (key: string, value: string | number): Promise<void> =>
        key === IMPORT_DONE ? Promise.reject(new Error('disk full')) : Promise.resolve())).assertTrue();
      expect(d.calls.join()).assertEqual('import /d/import-5 表.txt 2,remove import-5');
    });

    it('anImportWaitsForAnEngineThatKeepsAndOneThatFailsIsSaid', 0, async () => {
      const d = new Doors();
      const m = mail(5, -1);
      const imports = new Imports();
      d.kept = false;
      expect(await imports.run(d, m, d, YES, new Puts().put)).assertFalse();
      d.kept = true;
      const p = new Puts();
      let closed = false;
      await imports.run(d, m, d, () => false, p.put).catch(() => {
        closed = true;
      });
      expect(closed).assertTrue();
      expect(p.written.join()).assertEqual(`${IMPORT_TRIED} 5,${IMPORT_TRIED} 0`);
      expect(d.calls.length).assertEqual(0);
      d.throws = true;
      expect(await imports.run(d, m, d, YES, p.put)).assertFalse();
      expect(d.calls[0]).assertEqual('import /d/import-5 表.txt undefined');
      expect(importStatus(m)).assertEqual('表.txt：没导入完，可以再导入一次');
    });

    it('anExportIsMadeOnceAndReadyOrSaidToHaveFailed', 0, async () => {
      const d = new Doors();
      const p = new Puts();
      const m = mail(0, 0);
      await exportFor(d, m, d, 9, p.put);
      expect(d.calls.length).assertEqual(0);
      m.exportAsked = 8;
      await exportFor(d, m, d, 9, p.put);
      await exportFor(d, m, d, 10, p.put);
      expect(d.calls.join()).assertEqual('export /d/export-8.fxlb');
      expect(p.written.join()).assertEqual(EXPORT_DONE);
      expect(exportReady(m)).assertTrue();
      // its mark lost, not made again over the one there
      m.exportDone = '';
      d.there = ['export-8.fxlb'];
      await exportFor(d, m, d, 13, p.put);
      expect(d.calls.length).assertEqual(1);
      expect(exportReady(m)).assertTrue();
      m.exportDone = JSON.stringify({ id: 8, at: 9, install: '77', failed: false });
      m.exportAsked = 11;
      d.throws = true;
      await exportFor(d, m, d, 12, p.put);
      expect(exportToDo(m) || exportReady(m)).assertFalse();
      expect(exportStatus(m)).assertEqual('没能导出，点这里再试');
      // the id this install's backups carry stays known
      expect(exportResult(m)?.install).assertEqual('77');
    });

    it('anExportNotSavedStaysUntilTheNextIsMadeWithSomethingInIt', 0, async () => {
      const d = new Doors();
      const m = mail(0, 0);
      const now = (writes: [string, string | number][]): void => writes.forEach((w: [string, string | number]) => {
        if (w[0] === EXPORT_ASKED) {
          m.exportAsked = w[1] as number;
        } else {
          m.exportKept = w[1] as string;
        }
      });
      const swept = (): string => strayFiles(['export-8.fxlb', 'export-9.fxlb', 'export-10.fxlb'], m, []).join();
      m.exportAsked = 8;
      await exportFor(d, m, d, 100, new Puts().put);
      // not once what it holds was cleared
      m.clearedAt = 100;
      expect(exportRemakes(m)).assertFalse();
      m.clearedAt = 99;
      expect(exportRemakes(m)).assertTrue();
      now(exportAgain(m, 9));
      expect(m.exportAsked).assertEqual(9);
      m.clearedAt = 0;
      expect(exportRemakes(m)).assertFalse();
      expect(swept()).assertEqual('export-10.fxlb');
      d.throws = true;
      await exportFor(d, m, d, 101, new Puts().put);
      expect(exportUnsaved(m)?.at).assertEqual(100);
      expect(exportStatus(m).startsWith('没能重新导出；') && exportStatus(m).endsWith(' 导出好了，点这里存成文件')).assertTrue();
      expect(swept()).assertEqual('export-9.fxlb,export-10.fxlb');
      now(exportAgain(m, 10));
      d.throws = false;
      d.empty = true;
      await exportFor(d, m, d, 102, new Puts().put);
      expect(swept()).assertEqual('export-9.fxlb');
      expect(exportUnsaved(m)?.id).assertEqual(8);
      // the one kept saved, the one made after it is the one to save
      now(exportLet(m, 8));
      expect(swept()).assertEqual('export-8.fxlb,export-9.fxlb');
      expect(exportUnsaved(m)?.id).assertEqual(10);
      now(exportAgain(m, 11));
      d.empty = false;
      await exportFor(d, m, d, 103, new Puts().put);
      expect(swept()).assertEqual('export-8.fxlb,export-9.fxlb,export-10.fxlb');
      now(exportLet(m, 11));
      expect(exportUnsaved(m)).assertUndefined();
      expect(m.exportAsked).assertEqual(0);
    });

    it('anExportFromBeforeAClearIsSavedBeforeOneMadeAfterIt', 0, async () => {
      const d = new Doors();
      const m = mail(0, 0);
      m.exportKept = JSON.stringify({ id: 8, at: 80, install: '', failed: false, empty: false });
      m.exportAsked = 9;
      m.clearedAt = 85;
      await exportFor(d, m, d, 90, new Puts().put);
      expect(exportUnsaved(m)?.id).assertEqual(8);
      expect(exportRemakes(m)).assertFalse();
      expect(strayFiles(['export-8.fxlb', 'export-9.fxlb'], m, []).length).assertEqual(0);
      m.exportKept = '';
      expect(exportUnsaved(m)?.id).assertEqual(9);
      // another clear since
      m.exportKept = JSON.stringify({ id: 8, at: 80, install: '', failed: false, empty: false });
      m.clearedAt = 95;
      expect(exportUnsaved(m)?.id).assertEqual(8);
      expect(strayFiles(['export-8.fxlb', 'export-9.fxlb'], m, []).length).assertEqual(0);
      // both from before the clear: the later holds the earlier's
      m.clearedAt = 75;
      m.exportDone = '';
      await exportFor(d, m, d, 90, new Puts().put);
      m.clearedAt = 95;
      expect(exportUnsaved(m)?.id).assertEqual(9);
    });

    it('aClearDoneWhileTheExportsDialogIsUpIsAskedOverAgain', 0, async () => {
      const m = mail(0, 0);
      m.exportAsked = 8;
      m.exportDone = JSON.stringify({ id: 8, at: 80, install: '', failed: false, empty: false });
      let clearing = true;
      const asked: string[] = [];
      const now = (): ExportQuestion | undefined => exportQuestion(m, clearing);
      const choose = (taps: string[]): (q: ExportQuestion) => Promise<string> => (q: ExportQuestion) => {
        asked.push(q.buttons.join());
        // the keyboard clears under the first dialog
        m.clearedAt = 90;
        clearing = false;
        return Promise.resolve(taps[asked.length - 1]);
      };
      expect((await exportAnswer(now, choose([REMAKE, SAVE])))?.[0]).assertEqual(SAVE);
      expect(asked.join(' ')).assertEqual(`${SAVE},${REMAKE},${LET_GO},取消 ${SAVE},${LET_GO},取消`);
      // with none to save: what would be exported is no longer from before the clear
      m.exportAsked = 0;
      m.exportDone = '';
      clearing = true;
      asked.splice(0);
      expect(await exportAnswer(now, choose([MAKE, '取消']))).assertUndefined();
      expect(asked.length).assertEqual(2);
      asked.splice(0);
      expect((await exportAnswer(now, choose([MAKE])))?.[0]).assertEqual(MAKE);
      // an export waited for asks nothing
      m.exportAsked = 9;
      expect(await exportAnswer(now, choose([MAKE]))).assertUndefined();
    });

    it('anExportMadeWhileTheOneBeforeItIsSavedStays', 0, async () => {
      const d = new Doors();
      const m = mail(0, 0);
      m.exportKept = JSON.stringify({ id: 8, at: 80, install: '', failed: false, empty: false });
      m.exportAsked = 9;
      await exportFor(d, m, d, 90, new Puts().put);
      const keys = (id: number): string => exportLet(m, id).map((w: [string, string | number]) => w[0]).join();
      expect(keys(8)).assertEqual(EXPORT_KEPT);
      m.exportKept = '';
      expect(exportUnsaved(m)?.id).assertEqual(9);
      expect(strayFiles(['export-8.fxlb', 'export-9.fxlb'], m, []).join()).assertEqual('export-8.fxlb');
      expect(keys(9)).assertEqual(`${EXPORT_KEPT},${EXPORT_ASKED}`);
      // nor is one kept since let go with it
      m.exportKept = JSON.stringify({ id: 9, at: 90, install: '', failed: false, empty: false });
      m.exportAsked = 10;
      expect(keys(8)).assertEqual('');
    });

    it('anExportWhoseMarkWasLostIsNotMadeAgain', 0, async () => {
      const d = new Doors();
      const m = mail(0, 0);
      d.there = ['export-8.fxlb'];
      m.exportAsked = 8;
      await exportFor(d, m, d, 100, new Puts().put);
      m.clearedAt = 0;
      expect(exportRemakes(m)).assertFalse();
      expect(exportSaid(exportUnsaved(m) as ExportResult, 0).endsWith('它可能是清空以前的，删掉就找不回来了。')).assertTrue();
      // nor with an older one to be saved before it
      m.exportKept = JSON.stringify({ id: 7, at: 70, install: '', failed: false, empty: false });
      expect(exportUnsaved(m)?.id).assertEqual(7);
      m.clearedAt = 0;
      expect(exportRemakes(m)).assertFalse();
    });

    it('theExportFoundWhereTheRequestsAreLost', 0, () => {
      const names = ['export-8.fxlb', 'export-9.fxlb', 'export-10.fxlb.tmp', 'import-11'];
      const done = (empty: boolean): string => JSON.stringify({ id: 9, at: 90, install: '7', failed: false, empty: empty });
      const found = (there: string[], json: string): FileMail => {
        const m = mail(0, 0);
        m.exportDone = json;
        exportFound(there, json).forEach((w: [string, string | number]) => {
          if (w[0] === EXPORT_ASKED) {
            m.exportAsked = w[1] as number;
          } else {
            m.exportKept = w[1] as string;
          }
        });
        return m;
      };
      expect(found(names, done(false)).exportKept).assertEqual(done(false));
      expect(exportUnsaved(found(names, done(true)))?.id).assertEqual(8);
      expect(exportUnsaved(found(names, ''))?.id).assertEqual(9);
      expect(exportUnsaved(found(['import-11'], done(false)))).assertUndefined();
      // one from before a clear, and the one after it
      const both = found(names, JSON.stringify({ id: 9, at: 90, install: '7', failed: false, empty: false, clearedAt: 8 }));
      expect(exportUnsaved(both)?.id).assertEqual(8);
      expect(strayFiles(names, both, []).includes('export-9.fxlb')).assertFalse();
      both.exportKept = '';
      expect(exportUnsaved(both)?.id).assertEqual(9);
    });

    it('onlyAnUnsupportedSyncIsLetPass', 0, () => {
      expect(noSync(13900020)).assertTrue();
      expect(noSync(13900005) || noSync(13900025)).assertFalse();
    });

    it('anImportAskedForWhileOthersWaitIsDoneAfterThem', 0, async () => {
      const ask = (id: number, name: string): ImportAsk => ({ id: id, name: name, words: 2 });
      const m = mail(0, 0);
      m.importAsked = importAskedToo(m, ask(5, '甲.txt'));
      m.importAsked = importAskedToo(m, ask(6, '乙.txt'));
      expect(importStatus(m)).assertEqual('甲.txt：键盘打开、没在打字时导入\n乙.txt：键盘打开、没在打字时导入');
      expect(strayFiles(['import-4', 'import-5', 'import-6'], m, []).join()).assertEqual('import-4');
      const d = new Doors();
      const p = new Puts();
      const imports = new Imports();
      await imports.run(d, m, d, YES, p.put);
      expect(importToDo(m)?.id).assertEqual(6);
      const said = '导入完成：导入 2 个词，添加 1 个，屏蔽 0 个，3 行没能读懂';
      expect(importStatus(m)).assertEqual(`甲.txt：${said}\n乙.txt：键盘打开、没在打字时导入`);
      await imports.run(d, m, d, YES, p.put);
      expect(importStatus(m)).assertEqual(`甲.txt：${said}\n乙.txt：${said}`);
      expect(d.calls.join()).assertEqual('import /d/import-5 甲.txt 2,remove import-5,import /d/import-6 乙.txt 2,remove import-6');
      // the next drops those done, and their results go with them
      m.importAsked = importAskedToo(m, ask(7, '丙.txt'));
      expect(importStatus(m)).assertEqual('丙.txt：键盘打开、没在打字时导入');
      await imports.run(d, m, d, YES, p.put);
      expect(importResult(m)?.before?.length).assertEqual(0);
    });

    it('theOneRequestAnEarlierVersionLeftIsStillDone', 0, () => {
      const m = mail(5, 2);
      expect(importToDo(m)?.id).assertEqual(5);
      m.importAsked = importAskedToo(m, { id: 6, name: '乙.txt', words: 2 });
      expect(importsToDo(m).map((a: ImportAsk) => a.id).join()).assertEqual('5,6');
      m.importDone = '{"id":5,"done":{"outcome":"words"}}';
      expect(importsToDo(m).map((a: ImportAsk) => a.id).join()).assertEqual('6');
      ['[', 'null', '[null,3,{"id":"x"}]'].forEach((broken: string) => {
        m.importAsked = broken;
        expect(importToDo(m)).assertUndefined();
      });
    });

    it('onlyTheFilesOfNoRequestAreSwept', 0, () => {
      const names = ['import-4', 'import-5', 'import-5.tmp', 'import-6.tmp', 'export-8.fxlb', 'export-8.fxlb.tmp', 'export-7.fxlb',
        'words.json', 'custom_phrases.txt', 'words.json.tmp'];
      const m = mail(5, -1);
      m.exportAsked = 8;
      expect(strayFiles(names, m, [6]).join()).assertEqual('import-4,export-7.fxlb');
      m.exportDone = JSON.stringify({ id: 8, at: 9, install: '77', failed: false });
      expect(strayFiles(names, m, []).join()).assertEqual('import-4,import-6.tmp,export-7.fxlb');
      // given up, and the import answered
      m.exportAsked = 0;
      m.importDone = '{"id":5}';
      const d = new Doors();
      d.there = names;
      sweepFiles(d, m, []);
      expect(d.calls.length).assertEqual(7);
      expect(d.calls.some((c: string) => c.includes('words') || c.includes('phrases'))).assertFalse();
    });

    it('aClearDropsTheImportsItWouldTakeAndNamesEach', 0, () => {
      const list: ImportAsk = { id: 5, name: '表.txt', words: 2 };
      const other: ImportAsk = { id: 7, name: '词.dict', words: 3 };
      const backup: ImportAsk = { id: 6, name: '学.fxlb', words: -1 };
      const cleared = (asked: string, all: boolean, done: string = '', tried: number = 0): string => {
        const s = new Settings();
        s.appOk = true;
        s.imeOk = true;
        s.wordsGen = 1;
        s.importAsked = asked;
        s.importDone = done;
        s.importTried = tried;
        const put = clearAsk(s, all, 1, 0, false, false).find((w: [string, preferences.ValueType]) => w[0] === IMPORT_ASKED);
        const after = mail(0, 0);
        after.importAsked = String(put?.[1] ?? '');
        const left = put === undefined ? 'as it was' : put[1] === '' ? 'none' : importsAsked(after).map((x: ImportAsk) => x.name).join();
        return `${left}; ${clearNotes(s, all).join('')}`;
      };
      const gone = (...names: string[]): string => names.map((n: string) => `${n} 还没导入，清空后不再导入。`).join('');
      const asked = (...asks: ImportAsk[]): string => JSON.stringify(asks);
      expect(cleared(asked(list, backup), false)).assertEqual(`表.txt; ${gone('学.fxlb')}`);
      expect(cleared(asked(backup, list), false)).assertEqual(`表.txt; ${gone('学.fxlb')}`);
      expect(cleared(asked(list, other), false)).assertEqual('as it was; ');
      expect(cleared(asked(list, backup, other), false)).assertEqual(`表.txt,词.dict; ${gone('学.fxlb')}`);
      expect(cleared(asked(list, backup), true)).assertEqual(`none; ${gone('表.txt', '学.fxlb')}`);
      expect(cleared(asked(backup, list), true)).assertEqual(`none; ${gone('学.fxlb', '表.txt')}`);
      // 0.8.0's, a single one
      expect(cleared(JSON.stringify(backup), false)).assertEqual(`none; ${gone('学.fxlb')}`);
      expect(cleared(JSON.stringify(list), false)).assertEqual('as it was; ');
      expect(cleared(JSON.stringify(list), true)).assertEqual(`none; ${gone('表.txt')}`);
      // begun, it may be on its way in: what it brings is then left by a plain clear, and gone with 全部清空
      expect(cleared(asked(backup, list), false, '', 6)).assertEqual('表.txt; 学.fxlb 可能正在导入：导完再清，里面的词、固定、屏蔽会留下。');
      expect(cleared(asked(backup, list), true, '', 6)).assertEqual(`none; ${gone('学.fxlb', '表.txt')}`);
      // one done already is none of its business
      expect(cleared(asked(backup, list), false, '{"id":6}')).assertEqual('as it was; ');
    });

    it('aBatchIsListedAndDroppedThroughTheQueue', 0, () => {
      const d = new Doors();
      const batch: ImportBatch = { id: 3, file: '表.txt', day: 1, left: 2 };
      const op: WordOp = { id: 1, op: 'drop_import', kind: BLOCKED, text: '表.txt', pinyin: '', rows: [], batch: batch };
      const m: WordMail = { wordOps: JSON.stringify([op]), wordsDone: 0, wordsAsked: '', wordsAnswered: '', words: '', wordsUndo: '', clearedAt: 0 };
      const lists = wordsAnswer(d, m, 4).find((w: [string, string | number]) => w[0] === WORDS);
      expect(d.calls.join()).assertEqual('drop 3 表.txt');
      expect(listsOf(String(lists?.[1])).imports[0].file).assertEqual('表.txt');
      expect(batchDetail(batch)).assertEqual('1970-01-02 · 2 个词还不是你的');
    });

    it('theTextsSaid', 0, () => {
      expect(refusedSaid(picked('refused', 'BACKUP'))).assertEqual('不是本输入法的备份');
      expect(refusedSaid(picked('refused', 'BINARY'))).assertEqual('格式不支持：这不是文本文件');
      expect(refusedSaid(picked('refused', 'IO'))).assertEqual('没能读出文件：why');
      // a whole backup, by where it is restored
      expect(refusedSaid(picked('refused', 'BINARY'), true)).assertContain('到「备份与恢复」里点「从备份恢复」');
      const l: PickedList = {
        rime: false, charset: 'GBK', pinyinFirst: true, reading: 'Spaces', weight: 'Count', words: 2, textOnly: 1, unread: 0
      };
      expect(listDescribed(l)).assertEqual('词库文本 · GBK 编码 · 拼音在前 · 拼音用空格分开 · 第三列是词频 · 2 个词 · 1 个词没有拼音');
      const b = picked('backup', '');
      expect(importConfirm(b, mail(0, 0)).startsWith('把这份备份（旧版本的）和手机上学到的合并？')).assertTrue();
      b.made = 1;
      b.install = '77';
      const m = mail(0, 0);
      expect(importConfirm(b, m).includes('（别处来的）')).assertTrue();
      m.exportDone = JSON.stringify({ id: 1, at: 1, install: '77', failed: false });
      expect(importConfirm(b, m).includes('（这次安装存的）')).assertTrue();
      expect(exportName(new Date(2026, 0, 2))).assertEqual('youmo-words-20260102.fxlb');
      expect(nextId(9, 5)).assertEqual(10);
    });
  });
}
