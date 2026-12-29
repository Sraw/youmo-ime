import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { Settings } from '../main/ets/common/Settings';
import {
  ADDED, AnswerWatch, anyUnsaved, BLOCKED, correctsAgain, DEMOTED, ENGLISH, englishWaiting, EnglishRead, ImportBatch, ITEM_LISTS, itemDetail, itemRemoval, ItemRow, LEARNED, listsOf, ListsRead, listStatus, NO_PREDICT, PINS,
  TABLE_BLOCKS, opsMissed, opsOf, opsToDo, queued, removalAsked, resultSaid, undoRefused, WordLists, WordOp, WordRow,
  WORD_OPS, WORD_RESULTS, WORDS, WORDS_ANSWERED, WORDS_DONE, WordDoors, WordsGone, EnglishRow, englishDetail, englishFound, WordMail, WordPut, wordsAnswer, wordsAnswerPut
} from '../main/ets/common/Words';

const NAMED = (scheme: string): string => scheme === 'Xiaohe' ? '小鹤' : '';

// an engine's word doors that note what was asked of them
class Doors implements WordDoors {
  kept: boolean = true;
  unlisted: boolean = false;
  refusals: number = 0;
  fullDisk: boolean = false;
  calls: string[] = [];
  keeps(): boolean {
    return this.kept;
  }
  refused(): number {
    return this.refusals;
  }
  putWord(text: string, pinyin: string, block: boolean): WordPut {
    this.calls.push(`${block ? 'block' : 'add'}:${text}`);
    if (text === '炸') {
      throw new Error('boom');
    }
    return { outcome: 'put', pinyin: pinyin.length > 0 ? pinyin : 'guessed' };
  }
  undoes: string = 'done';
  removeWords(kind: string, rows: WordRow[]): WordsGone {
    this.calls.push(`remove:${rows.map((r: WordRow) => r.text).join()}`);
    this.refusals += this.fullDisk ? 1 : 0;
    return { count: rows.length, undo: rows.map((r: WordRow) => r.text).join() };
  }
  undoRemoval(undo: string): string {
    this.calls.push(`undo:${undo}`);
    return this.undoes;
  }
  editWord(kind: string, word: WordRow, text: string, pinyin: string): WordPut {
    this.calls.push(`edit:${word.text}>${text} ${pinyin}`);
    return { outcome: 'put', pinyin: pinyin };
  }
  userWords(kind: string): WordRow[] {
    return [];
  }
  listItems(list: string): ItemRow[] {
    if (this.unlisted) {
      throw new Error('not listed');
    }
    return [item(list, 'full', '')];
  }
  removeItems(list: string, items: ItemRow[]): number {
    this.calls.push(`unlist:${list}:${items.map((r: ItemRow) => r.text).join()}`);
    return items.length;
  }
  importBatches(): ImportBatch[] {
    return [{ id: 3, file: '表.txt', day: 1, left: 2 }];
  }
  dropImport(batch: ImportBatch): number {
    this.calls.push(`drop:${batch.id}`);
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

function w(text: string, count: number, kept: boolean): EnglishRow {
  return { text: text, count: count, neverCorrected: kept, added: false };
}

function item(text: string, form: string, scheme: string): ItemRow {
  return { text: text, reading: '', prev: '', kind: '', keys: '', shown: 'ni', form: form, scheme: scheme, old: false };
}

function mail(ops: WordOp[], done: number, asked: string, answered: string): WordMail {
  return { wordOps: JSON.stringify(ops), wordsDone: done, wordsAsked: asked, wordsAnswered: answered, words: '', wordsUndo: '', clearedAt: 0 };
}

function opOf(id: number, kind: string, text: string, how: string): WordOp {
  return { id: id, op: how, kind: kind, text: text, pinyin: '', rows: how === 'remove' ? [row(text, '', 0)] : [] };
}

function undoOf(id: number, of: number): WordOp {
  return { id: id, op: 'undo', kind: ADDED, text: '', pinyin: '', rows: [], of: of };
}

function valueOf(writes: [string, string | number][], key: string): string | number | undefined {
  return writes.find((w: [string, string | number]) => w[0] === key)?.[1];
}

function row(text: string, pinyin: string, count: number): WordRow {
  return { text: text, pinyin: pinyin, count: count, lastUsed: 0, idle: 0, order: 0, table: '' };
}

function op(kind: string, text: string): WordOp {
  return { id: 0, op: 'add', kind: kind, text: text, pinyin: '', rows: [] };
}

export default function wordsTest() {
  describe('words', () => {
    it('opsAreNumberedOnAndThoseDoneDropped', 0, () => {
      let ops = queued([], 0, op(ADDED, '甲'), 0);
      ops = queued(ops, 0, op(ADDED, '乙'), 0);
      expect(ops.map((o: WordOp) => o.id).join(',')).assertEqual('1,2');
      // the keyboard did the first: it goes, and the next is numbered past both
      ops = queued(ops, 1, op(BLOCKED, '丙'), 0);
      expect(ops.map((o: WordOp) => `${o.id}${o.text}`).join(',')).assertEqual('2乙,3丙');
      // all done: numbering goes on past what was done, so the keyboard never skips a new one as done
      expect(queued([], 3, op(ADDED, '丁'), 0)[0].id).assertEqual(4);
      // the keyboard's mark not read (0) and nothing queued: the time still numbers it past the 7 done
      expect(queued([], 0, op(ADDED, '戊'), 1700000000000)[0].id > 7).assertTrue();
      expect(opsToDo(opsOf(JSON.stringify(ops)), 2).map((o: WordOp) => o.text).join('')).assertEqual('丙');
    });

    it('badJsonReadsAsNone', 0, () => {
      expect(opsOf('').length).assertEqual(0);
      expect(opsOf('{').length).assertEqual(0);
      expect(opsOf('{"a":1}').length).assertEqual(0);
      expect(listsOf('nope').at).assertEqual(0);
      const lists = new WordLists();
      lists.at = 5;
      lists.learned = [row('我们', 'wo men', 2)];
      const back = listsOf(JSON.stringify(lists));
      expect(back.at).assertEqual(5);
      expect(back.of(LEARNED)[0].text).assertEqual('我们');
      expect(back.of(ADDED).length).assertEqual(0);
    });

    it('aRemovalAsksHowMany', 0, () => {
      expect(removalAsked(LEARNED, 1)).assertEqual('删除这 1 个词？');
      expect(removalAsked(BLOCKED, 2)).assertEqual('恢复显示这 2 个词？');
    });

    it('englishRowsAreMadeOnceForAsLongAsNothingChanged', 0, () => {
      const read = new EnglishRead();
      const listed = [w('hello', 3, false), w('youmo', 2, false)];
      const ops = JSON.stringify([{ id: 5, op: 'forget_english', kind: '', text: '', pinyin: '', rows: [], english: [w('hello', 3, false)] } as WordOp]);
      const waiting = read.waiting(listed, ops, 0);
      expect(waiting.map((r: EnglishRow) => r.text).join()).assertEqual('youmo');
      expect(read.waiting(listed, ops, 0) === waiting).assertTrue();
      expect(read.waiting(listed, ops, 5).length).assertEqual(2);
      expect(read.waiting(listed, '', 5).length).assertEqual(2);
      const all = read.waiting(listed, '', 5);
      const found = read.found(all, 'he');
      expect(found.map((r: EnglishRow) => r.text).join()).assertEqual('hello');
      expect(read.found(all, 'he') === found).assertTrue();
      expect(read.found(all, 'yo').map((r: EnglishRow) => r.text).join()).assertEqual('youmo');
      expect(read.found(waiting, 'yo').length + read.found([], 'yo').length).assertEqual(1);
    });

    // @Uat("WD-132")
    it('englishForgottenIsOffTheListAtOnceAndUndoneByWhatWasKeptOfIt', 0, () => {
      const start = 1_700_000_000_000;
      const forget: WordOp = {
        id: start, op: 'forget_english', kind: '', text: '', pinyin: '', rows: [], english: [w('hello', 3, false), w('world', 1, false)]
      };
      const back: WordOp = { id: start + 9, op: 'undo', kind: ENGLISH, text: '', pinyin: '', rows: [], english: forget.english, of: start };
      const listed = [w('hello', 3, false), w('youmo', 2, false), w('world', 1, false)];
      const texts = (ops: WordOp[], done: number): string => englishWaiting(listed, ops, done).map((r: EnglishRow) => r.text).join();
      expect(texts([forget], 0)).assertEqual('youmo');
      // both asked before the keyboard next opens: as if neither was
      expect(texts([forget, back], 0)).assertEqual('hello,youmo,world');
      expect(englishWaiting([w('youmo', 2, false)], [back], start).map((r: EnglishRow) => r.text).join()).assertEqual('hello,world,youmo');

      const d = new Doors();
      const m = mail([forget], 0, 'a', '');
      wordsAnswer(d, m, start + 1);
      expect(d.calls.join(';')).assertEqual('forget_english:hello,world');
      const next = mail([back], start, 'b', 'a');
      next.wordsUndo = m.wordsUndo;
      wordsAnswer(d, next, start + 10);
      expect(d.calls[1]).assertEqual('undo:english hello,world');
      // neither was done
      d.calls = [];
      wordsAnswer(d, mail([forget, back], 0, 'c', ''), start + 10);
      expect(d.calls.length).assertEqual(0);
    });

    // @Uat("WD-126")
    it('aRemovalNotYetDoneIsTakenBackWithNothingAskedOfTheEngine', 0, () => {
      const d = new Doors();
      const ops = [opOf(1, ADDED, '甲', 'remove'), opOf(2, ADDED, '乙', 'remove'), undoOf(3, 1)];
      expect(listStatus(0, ops, 0).endsWith('1 项改动下次打开键盘时生效')).assertTrue();
      const m = mail(ops, 0, 'a', '');
      const results = valueOf(wordsAnswer(d, m, 1), WORD_RESULTS) as string;
      expect(d.calls.join()).assertEqual('remove:乙');
      expect(results).assertEqual('{"1":"done","2":"removed:1","3":"done"}');
      expect(m.wordsDone).assertEqual(3);
    });

    // @Uat("WD-126")
    it('aRemovalDoneIsUndoneByWhatWasKeptOfItOnceAndForAnHour', 0, () => {
      const d = new Doors();
      const start = 1_700_000_000_000;
      const m = mail([opOf(start, ADDED, '甲', 'remove')], 0, 'a', '');
      wordsAnswer(d, m, start + 1);
      // listed again before the undo, by another request
      m.wordsAsked = 'b';
      wordsAnswer(d, m, start + 2);
      const undone = (id: number, now: number, undo: string, cleared: number): string => {
        const next = mail([undoOf(id, start)], id - 1, 'b', 'b');
        next.wordsUndo = undo;
        next.clearedAt = cleared;
        d.calls = [];
        const said = valueOf(wordsAnswer(d, next, now), WORD_RESULTS) as string;
        m.wordsUndo = next.wordsUndo;
        return `${JSON.parse(said)[String(id)]} ${d.calls.join()}`;
      };
      const kept = m.wordsUndo;
      expect(undone(start + 9, start + 10, kept, 0)).assertEqual('done undo:甲');
      expect(undone(start + 19, start + 20, m.wordsUndo, 0)).assertEqual('gone ');
      // the hour is to the tap, not to when the keyboard next opens
      expect(undone(start + 9, start + 86_400_000, kept, 0)).assertEqual('done undo:甲');
      expect(undone(start + 3_600_000, start + 3_600_001, kept, 0)).assertEqual('gone ');
      expect(undone(start + 9, start + 10, kept, start + 5)).assertEqual('gone ');
      d.undoes = 'failed';
      expect(undone(start + 9, start + 10, kept, 0)).assertEqual('undo_failed undo:甲');
      expect(resultSaid('undo_failed')).assertEqual('没撤销成：学到的词现在存不下');
      // refused: kept however long, to be asked again
      d.undoes = 'done';
      expect(undone(start + 7_200_000, start + 7_200_001, m.wordsUndo, 0)).assertEqual('done undo:甲');
      expect(opsMissed([undoOf(start + 9, start)], start + 9, `{"${start + 9}":"gone"}`).join()).assertEqual('「撤销」已经撤销不了了');
    });

    // @Uat("WD-126")
    it('anUndoTheDiskRefusedIsOfferedAgainTillSomethingElseIsAsked', 0, () => {
      const ops = [undoOf(5, 1)];
      expect(undoRefused(ops, 5, '{"5":"undo_failed"}')?.of).assertEqual(1);
      expect(undoRefused(ops, 5, '{"5":"done"}')).assertUndefined();
      expect(undoRefused(ops, 4, '{"5":"undo_failed"}')).assertUndefined();
      expect(undoRefused([undoOf(5, 1), opOf(6, ADDED, '乙', 'remove')], 5, '{"5":"undo_failed"}')).assertUndefined();
      expect(undoRefused(ops, 5, 'null')).assertUndefined();
    });

    // @Uat("WD-127")
    it('aWordAddedByHandIsNotOfferedToBeCorrectedAgain', 0, () => {
      const row = (never: boolean, added: boolean): EnglishRow => ({ text: 'teh', count: 1, neverCorrected: never, added: added });
      expect([correctsAgain(row(true, false)), correctsAgain(row(true, true)), correctsAgain(row(false, false))].join()).assertEqual('true,false,false');
    });

    it('aWordIsEditedByOneRequest', 0, () => {
      const d = new Doors();
      const edit = opOf(1, ADDED, '乙', 'edit');
      edit.rows = [row('甲', 'jia', 0)];
      edit.pinyin = 'yi';
      const results = valueOf(wordsAnswer(d, mail([edit], 0, 'a', ''), 1), WORD_RESULTS) as string;
      expect(d.calls.join()).assertEqual('edit:甲>乙 yi');
      expect(results).assertEqual('{"1":"put:yi"}');
    });

    it('resultsSayWhatAndroidSays', 0, () => {
      expect(resultSaid(undefined)).assertEqual('下次打开键盘时生效');
      expect(resultSaid('unknown')).assertEqual('找不到读音，请填写拼音');
      expect(resultSaid('invalid')).assertEqual('拼音和词对不上：每个字一个音节');
      expect(resultSaid('put:wo men')).assertEqual('');
      expect(resultSaid('unsaved')).assertEqual('没全存下：腾出空间，再试一次');
    });

    it('theMailboxIsReadFromEachSidesFile', 0, () => {
      const app = new Map<string, preferences.ValueType>([[WORD_OPS, '[{"id":1}]'], [WORDS_DONE, 9]]);
      const ime = new Map<string, preferences.ValueType>([[WORDS_DONE, 1], [WORDS, '{"at":3}'], [WORD_OPS, 'x']]);
      const s = Settings.from((k: string, f: preferences.ValueType) => app.get(k) ?? f,
        (k: string, f: preferences.ValueType) => ime.get(k) ?? f);
      expect(s.wordOps).assertEqual('[{"id":1}]');
      expect(s.wordsDone).assertEqual(1);
      expect(listsOf(s.words).at).assertEqual(3);
    });

    it('theKeyboardDoesTheOpsInOrderMarksTheLastDoneAndListsOnce', 0, () => {
      const d = new Doors();
      // asked in this order: add then remove (the reverse would leave it added)
      const ops = [opOf(9, ADDED, '乙', 'remove'), opOf(8, ADDED, '乙', 'add'), opOf(3, ADDED, '甲', 'add')];
      const w = wordsAnswer(d, mail(ops, 3, 'a1', ''), 50);
      expect(d.calls.join('|')).assertEqual('add:乙|remove:乙');
      expect(valueOf(w, WORDS_DONE)).assertEqual(9);
      expect(JSON.parse(valueOf(w, WORD_RESULTS) as string)['8']).assertEqual('put:guessed');
      expect(valueOf(w, WORDS_ANSWERED)).assertEqual('a1');
      expect(listsOf(valueOf(w, WORDS) as string).at).assertEqual(50);
      // all done and the lists answered: nothing again
      const again = new Doors();
      expect(wordsAnswer(again, mail(ops, 9, 'a1', 'a1'), 60).length).assertEqual(0);
      expect(again.calls.length).assertEqual(0);
      // asked again with nothing to do: the lists alone
      const lists = wordsAnswer(new Doors(), mail(ops, 9, 'a2', 'a1'), 70);
      expect(valueOf(lists, WORDS_DONE) === undefined).assertTrue();
      expect(valueOf(lists, WORDS_ANSWERED)).assertEqual('a2');
    });

    it('theRequestIsMarkedAnsweredOnlyOnceTheListsAreWritten', 0, async (done: Function) => {
      const doors = new Doors();
      const m = mail([], 0, 'a1', '');
      const keys: string[] = [];
      let failed = false;
      await wordsAnswerPut(doors, m, 5, true, (key: string, value: string | number) => {
        keys.push(key);
        return key === WORDS ? Promise.reject(new Error('disk full')) : Promise.resolve();
      }).catch(() => {
        failed = true;
      });
      expect(failed).assertTrue();
      expect(keys.includes(WORDS_ANSWERED)).assertFalse();
      // asked again at the next field
      expect(m.wordsAnswered).assertEqual('');
      const written: string[] = [];
      await wordsAnswerPut(doors, m, 6, true, (key: string, value: string | number) => {
        written.push(key);
        return Promise.resolve();
      });
      expect(written.join(',')).assertEqual(`${WORDS},${WORDS_ANSWERED}`);
      expect(m.wordsAnswered).assertEqual('a1');
      done();
    });

    // @Uat("WD-126")
    it('whatUndoesARemovalIsNotedBeforeItIsMarkedDone', 0, async (done: Function) => {
      const m = mail([opOf(1, ADDED, '甲', 'remove')], 0, 'a', '');
      const steps: string[] = [];
      await wordsAnswerPut(new Doors(), m, 5, true, (key: string, value: string | number) => {
        steps.push(key);
        return Promise.resolve();
      }, () => {
        steps.push(`${m.wordsDone} ${m.wordsUndo}`);
      });
      expect(steps.slice(0, 2).join()).assertEqual(`1 {"id":1,"undo":"甲"},${WORDS_DONE}`);
      done();
    });

    it('nothingIsAnsweredWhileTheDataDirectoryIsNotFound', 0, async (done: Function) => {
      const doors = new Doors();
      const m = mail([opOf(1, '', '你好', 'add')], 0, 'a1', '');
      let puts = 0;
      await wordsAnswerPut(doors, m, 5, false, (key: string, value: string | number) => {
        puts++;
        return Promise.resolve();
      });
      expect(puts).assertEqual(0);
      expect(m.wordsDone).assertEqual(0);
      expect(m.wordsAnswered).assertEqual('');
      done();
    });

    it('aReadKeptForALaterFieldHoldsTheMarksWrittenSoNothingIsDoneTwice', 0, () => {
      // the keyboard keeps its last read when the next does not read (Typing.readSettings): the same mail again
      const ops = [opOf(5, LEARNED, '我们', 'remove')];
      const kept = mail(ops, 0, 'a1', '');
      const d = new Doors();
      expect(wordsAnswer(d, kept, 10).length > 0).assertTrue();
      expect(kept.wordsDone).assertEqual(5);
      expect(kept.wordsAnswered).assertEqual('a1');
      expect(wordsAnswer(d, kept, 20).length).assertEqual(0);
      expect(d.calls.join('|')).assertEqual('remove:我们');
    });

    it('itemsAreTakenOffTheirListAndListedWithTheWords', 0, () => {
      const d = new Doors();
      const ops = [opOf(1, PINS, '', 'unlist'), opOf(2, DEMOTED, '', 'unlist')];
      ops[0].items = [item('你', 'full', '')];
      const w = wordsAnswer(d, mail(ops, 0, 'a1', ''), 50);
      expect(d.calls.join('|')).assertEqual('unlist:pins:你|unlist:demoted:');
      expect(JSON.parse(valueOf(w, WORD_RESULTS) as string)['1']).assertEqual('removed:1');
      const lists = listsOf(valueOf(w, WORDS) as string);
      // each list under its own name
      ITEM_LISTS.forEach((k: string[]) => expect(lists.items(k[0]).map((i: ItemRow) => i.text).join()).assertEqual(k[0]));
      lists.blocked = [row('甲', 'jia', 0), row('乙', 'yi', 0)];
      expect(lists.blockedThatReturn()).assertEqual(3);
      // lists an older build wrote have none
      expect(listsOf('{"at":3}').items(PINS).length).assertEqual(0);
      expect(opsMissed(ops, 2, '{"1":"failed:boom"}').join('|')).assertEqual('「你」没做成：boom');
      expect(listStatus(0, ops, 1)).assertEqual('还没用键盘打过字：打几个字再回来；1 项改动下次打开键盘时生效');
    });

    // @Uat("PY-94")
    it('aTablesKeyboardIsNamedAfterTheTable', 0, () => {
      expect(itemDetail(item('你', 'table_keys14', '五笔98'), PINS, NAMED)).assertEqual('在 ni 下第一 · 五笔98 · 14 键');
    });

    it('itemsSayWhatAndroidSays', 0, () => {
      expect(itemDetail(item('你', 'full', ''), PINS, NAMED)).assertEqual('在 ni 下第一 · 全拼');
      expect(itemDetail(item('你', 'shuangpin_keys18', 'Xiaohe'), DEMOTED, NAMED)).assertEqual('在 ni 下排到第一页后面 · 双拼 18 键 · 小鹤');
      expect(itemDetail(item('你', 'strokes', ''), TABLE_BLOCKS, NAMED)).assertEqual('在 ni 下不显示 · 笔画查字');
      const off = item('们', '', '');
      expect(itemDetail(off, NO_PREDICT, NAMED)).assertEqual('整段：哪里都不再联想');
      off.prev = '我';
      expect(itemDetail(off, NO_PREDICT, NAMED)).assertEqual('不再跟在「我」后面联想');
      const old = item('你', 'zhuyin_nine', '');
      old.old = true;
      expect(itemDetail(old, PINS, NAMED)).assertEqual('旧记录，已不起作用 · ni · 注音九键');
      expect(ITEM_LISTS.map((k: string[]) => itemRemoval(k[0])).join()).assertEqual('恢复联想,取消固定,取消往后排,恢复显示');
    });

    it('listsThatDoNotListLeaveTheOpsDoneAndAreListedLater', 0, () => {
      const d = new Doors();
      d.unlisted = true;
      const m = mail([opOf(5, ADDED, '甲', 'add')], 0, 'a', 'a');
      const writes = wordsAnswer(d, m, 9);
      expect(writes.map((w: [string, string | number]) => w[0]).join()).assertEqual([WORDS_DONE, WORD_RESULTS, WORDS_ANSWERED].join());
      expect(valueOf(writes, WORDS_DONE)).assertEqual(5);
      d.unlisted = false;
      expect(wordsAnswer(d, m, 10).map((w: [string, string | number]) => w[0]).join()).assertEqual([WORDS, WORDS_ANSWERED].join());
      expect(d.calls.join()).assertEqual('add:甲');
    });

    it('listsAreParsedOnceForEachTextRead', 0, () => {
      const read = new ListsRead();
      const json = JSON.stringify({ at: 5, added: [row('甲', 'jia', 0)], learned: [], blocked: [] });
      const first = read.of(json);
      expect(read.of(json) === first).assertTrue();
      expect(first.added.length).assertEqual(1);
      expect(read.of('').at).assertEqual(0);
    });

    it('opsTheKeyboardCouldNotDoAreSaid', 0, () => {
      const ops = [opOf(2, ADDED, '乙', 'add'), opOf(1, ADDED, 'abc', 'add'), opOf(3, BLOCKED, '丙', 'block'),
        opOf(4, ADDED, '丁', 'add')];
      const results = JSON.stringify({ '1': 'unknown', '2': 'put:yi', '3': 'failed:boom', '4': 'unknown' });
      // 4 not done yet: not said, whatever an older batch wrote
      expect(opsMissed(ops, 3, results).join('|')).assertEqual('「abc」找不到读音，请填写拼音|「丙」没做成：boom');
      expect(opsMissed(ops, 3, '').length).assertEqual(0);
    });

    it('anEngineThatDoesNotKeepDoesNothingAndOneFailingOpLetsTheRestBeDone', 0, () => {
      const d = new Doors();
      d.kept = false;
      const ops = [opOf(1, ADDED, '炸', 'add'), opOf(2, BLOCKED, '丙', 'block'), opOf(3, ADDED, '丁', 'forget')];
      expect(wordsAnswer(d, mail(ops, 0, 'a', ''), 1).length).assertEqual(0);
      expect(d.calls.length).assertEqual(0);
      d.kept = true;
      const w = wordsAnswer(d, mail(ops, 0, 'a', ''), 1);
      const results = JSON.parse(valueOf(w, WORD_RESULTS) as string) as Record<string, string>;
      expect(results['1']).assertEqual('failed:boom');
      expect(results['2']).assertEqual('put:guessed');
      // an op it does not know is not taken for an add
      expect(results['3']).assertEqual('failed:unknown op forget');
      expect(d.calls.join('|')).assertEqual('add:炸|block:丙');
      expect(valueOf(w, WORDS_DONE)).assertEqual(3);
      // a broken entry in the queue does not stop the rest
      expect(opsOf('[null, {"id": "x"}, {"id": 4, "op": "add"}]').map((o: WordOp) => o.id).join()).assertEqual('4');
    });

    it('aRemovalTheDiskRefusedIsSaidAndTheNextOneIsNot', 0, () => {
      const d = new Doors();
      d.fullDisk = true;
      const ops = [opOf(1, ADDED, '甲', 'remove')];
      const results = valueOf(wordsAnswer(d, mail(ops, 0, 'a', ''), 1), WORD_RESULTS) as string;
      expect(results).assertEqual('{"1":"unsaved"}');
      expect(anyUnsaved(results)).assertTrue();
      d.fullDisk = false;
      const next = valueOf(wordsAnswer(d, mail([opOf(2, ADDED, '甲', 'remove')], 1, 'a', ''), 1), WORD_RESULTS) as string;
      expect(anyUnsaved(next)).assertFalse();
    });

    it('aResetOfATableQueuedByAnOlderAppIsDoneWithNothingSaid', 0, () => {
      const d = new Doors();
      const ops = [opOf(1, '', '', 'reset_table')];
      const results = valueOf(wordsAnswer(d, mail(ops, 0, 'a', ''), 1), WORD_RESULTS) as string;
      expect(results).assertEqual('{"1":"done"}');
      expect(d.calls.length).assertEqual(0);
      expect(opsMissed(ops, 1, results).length).assertEqual(0);
    });

    it('englishWordsGoThroughTheMailbox', 0, () => {
      const d = new Doors();
      const forget = opOf(3, '', '', 'forget_english');
      forget.english = [{ text: 'zork', count: 1, neverCorrected: false, added: false }];
      const ops = [opOf(1, '', 'youmo', 'add_english'), opOf(2, '', '你', 'add_english'), forget,
        opOf(4, '', 'youmo', 'restore_english')];
      const w = wordsAnswer(d, mail(ops, 0, 'a', ''), 1);
      expect(d.calls.join('|'))
        .assertEqual('add_english:youmo|add_english:你|forget_english:zork|restore_english:youmo');
      const results = valueOf(w, WORD_RESULTS) as string;
      expect(JSON.stringify(JSON.parse(results)))
        .assertEqual('{"1":"put:","2":"not_english","3":"removed:1","4":"done"}');
      expect(opsMissed(ops, 4, results).join('|')).assertEqual('「你」只能是字母，中间可以有撇号或连字符');
      expect(listsOf(valueOf(w, WORDS) as string).english.length).assertEqual(0);
      expect(listsOf('{"at":3}').english.length).assertEqual(0);
    });

    it('englishWordsSayAndSearchAsAndroidsDo', 0, () => {
      expect(englishDetail(w('dont', 2.6, false))).assertEqual('打过 3 次');
      expect(englishDetail(w('dont', 0, false))).assertEqual('打过 1 次');
      expect(englishDetail(w('youmo', 5, true))).assertEqual('不再自动改');
      const rows = [w('undo', 1, false), w("don't", 1, false), w('do', 1, false)];
      expect(englishFound(rows, 'do').map((r: EnglishRow) => r.text).join()).assertEqual("don't,do,undo");
      expect(englishFound(rows, ' ').length).assertEqual(3);
    });

    it('aShownPageLooksAgainUntilWhatItAskedForIsThere', 0, async () => {
      let answered = false;
      let looked = 0;
      const watch = new AnswerWatch(() => !answered, () => {
        looked++;
        answered = looked === 3;
      });
      const passed = (ms: number): Promise<void> => new Promise<void>((done: () => void) => {
        setTimeout(done, ms);
      });
      watch.shown(5);
      for (let i = 0; i < 100 && !answered; i++) {
        await passed(50);
      }
      await passed(50);
      expect(looked).assertEqual(3);
      answered = false;
      watch.hidden();
      await passed(50);
      expect(looked).assertEqual(3);
    });
  });
}
