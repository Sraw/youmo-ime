import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { clearAsk, Settings } from '../main/ets/common/Settings';
import {
  batchDetail, EXPORT_ASKED, EXPORT_DONE, EXPORT_KEPT, exportAgain, Exported, exportFor, exportFound, exportLet, exportName, exportReady, exportRemakes, exportResult, ExportResult, exportSaid, exportStatus,
  exportToDo, exportUnsaved, noSync, FileDoors, FileMail, IMPORT_ASKED,
  IMPORT_DONE, IMPORT_TRIED, importConfirm, ImportCounts, importResult, Imports, importStatus, importToDo, listDescribed, MailFiles,
  nextId, PickedFile, PickedList, refusedSaid, strayFiles, sweepFiles
} from '../main/ets/common/WordFiles';
import { BLOCKED, listsOf, WordDoors, WordMail, WordPut, WordRow, ItemRow, ImportBatch, WordOp, WORDS, wordsAnswer } from '../main/ets/common/Words';

class Doors implements FileDoors, MailFiles, WordDoors {
  kept: boolean = true;
  throws: boolean = false;
  empty: boolean = false;
  calls: string[] = [];
  there: string[] = [];
  outcome: string = 'words';
  keeps(): boolean {
    return this.kept;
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
    return { outcome: this.outcome, imported: 2, added: 1, blocked: 0, unread: 3 };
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
  removeWords(kind: string, rows: WordRow[]): number {
    return 0;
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
    exportKept: '', exportDone: ''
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
      expect(exportRemakes(m, 100)).assertFalse();
      expect(exportRemakes(m, 99)).assertTrue();
      now(exportAgain(m, 9));
      expect(m.exportAsked).assertEqual(9);
      expect(exportRemakes(m, 0)).assertFalse();
      expect(swept()).assertEqual('export-10.fxlb');
      d.throws = true;
      await exportFor(d, m, d, 101, new Puts().put);
      expect(exportUnsaved(m)?.at).assertEqual(100);
      expect(exportStatus(m).startsWith('没能重新导出；键盘 ')).assertTrue();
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
      expect(exportRemakes(m, 0)).assertFalse();
      expect(exportSaid(exportUnsaved(m) as ExportResult, 0).endsWith('它可能是清空以前的，删掉就找不回来了。')).assertTrue();
      // nor with an older one to be saved before it
      m.exportKept = JSON.stringify({ id: 7, at: 70, install: '', failed: false, empty: false });
      expect(exportUnsaved(m)?.id).assertEqual(7);
      expect(exportRemakes(m, 0)).assertFalse();
    });

    it('theExportFoundWhereTheRequestsAreLost', 0, () => {
      const names = ['export-8.fxlb', 'export-9.fxlb', 'export-10.fxlb.tmp', 'import-11'];
      const done = (empty: boolean): string => JSON.stringify({ id: 9, at: 90, install: '7', failed: false, empty: empty });
      const id = (json: string): number => (JSON.parse(json) as ExportResult).id;
      expect(exportFound(names, done(false))).assertEqual(done(false));
      expect(id(exportFound(names, done(true)))).assertEqual(8);
      expect(id(exportFound(names, ''))).assertEqual(9);
      expect(exportFound(['import-11'], done(false))).assertEqual('');
    });

    it('onlyAnUnsupportedSyncIsLetPass', 0, () => {
      expect(noSync(13900020)).assertTrue();
      expect(noSync(13900005) || noSync(13900025)).assertFalse();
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

    it('aClearDropsTheImportItWouldTake', 0, () => {
      const asks = (words: number, all: boolean): boolean => {
        const s = new Settings();
        s.appOk = true;
        s.imeOk = true;
        s.wordsGen = 1;
        s.importAsked = mail(5, words).importAsked;
        return clearAsk(s, all, 1, 0, false, false).some((w: [string, preferences.ValueType]) => w[0] === IMPORT_ASKED && w[1] === '');
      };
      expect(asks(2, true)).assertTrue();
      expect(asks(-1, false)).assertTrue();
      expect(asks(2, false)).assertFalse();
    });

    it('aBatchIsListedAndDroppedThroughTheQueue', 0, () => {
      const d = new Doors();
      const batch: ImportBatch = { id: 3, file: '表.txt', day: 1, left: 2 };
      const op: WordOp = { id: 1, op: 'drop_import', kind: BLOCKED, text: '表.txt', pinyin: '', rows: [], batch: batch };
      const m: WordMail = { wordOps: JSON.stringify([op]), wordsDone: 0, wordsAsked: '', wordsAnswered: '' };
      const lists = wordsAnswer(d, m, 4).find((w: [string, string | number]) => w[0] === WORDS);
      expect(d.calls.join()).assertEqual('drop 3 表.txt');
      expect(listsOf(String(lists?.[1])).imports[0].file).assertEqual('表.txt');
      expect(batchDetail(batch)).assertEqual('1970-01-02 · 2 个词还不是你的');
    });

    it('theTextsSaid', 0, () => {
      expect(refusedSaid(picked('refused', 'BACKUP'))).assertEqual('不是本输入法的备份');
      expect(refusedSaid(picked('refused', 'BINARY'))).assertEqual('格式不支持：这不是文本文件');
      expect(refusedSaid(picked('refused', 'IO'))).assertEqual('没能读出文件：why');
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
