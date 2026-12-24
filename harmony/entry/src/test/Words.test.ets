import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { Settings } from '../main/ets/common/Settings';
import {
  ADDED, anyUnsaved, BLOCKED, DEMOTED, ImportBatch, ITEM_LISTS, itemDetail, itemRemoval, ItemRow, LEARNED, listsOf, ListsRead, listStatus, NO_PREDICT, PINS,
  TABLE_BLOCKS, opsMissed, opsOf, opsToDo, queued, removalAsked, resultSaid, wordDetail, WordLists, WordOp, WordRow,
  WORD_OPS, WORD_RESULTS, WORDS, WORDS_ANSWERED, WORDS_DONE, WordDoors, EnglishRow, englishDetail, englishFound, WordMail, WordPut, wordsAnswer, wordsAnswerPut, wordsFound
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
  removeWords(kind: string, rows: WordRow[]): number {
    this.calls.push(`remove:${rows.map((r: WordRow) => r.text).join()}`);
    this.refusals += this.fullDisk ? 1 : 0;
    return rows.length;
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
  forgetEnglishWords(texts: string[]): void {
    this.calls.push(`forget_english:${texts.join()}`);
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
  return { wordOps: JSON.stringify(ops), wordsDone: done, wordsAsked: asked, wordsAnswered: answered };
}

function opOf(id: number, kind: string, text: string, how: string): WordOp {
  return { id: id, op: how, kind: kind, text: text, pinyin: '', rows: how === 'remove' ? [row(text, '', 0)] : [] };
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

    it('searchMatchesTextOrPinyinWithoutSpaces', 0, () => {
      const rows = [row('幽默', 'you mo', 0), row('我们', 'wo men', 3)];
      expect(wordsFound(rows, 'youm').map((w: WordRow) => w.text).join()).assertEqual('幽默');
      expect(wordsFound(rows, '我').map((w: WordRow) => w.text).join()).assertEqual('我们');
      expect(wordsFound(rows, ' ').length).assertEqual(2);
      // the word in any case, ' ignored, prefix matches first
      const more = [row('我们的', "wo'men de", 1), row('iPhone', 'iphone', 1), row('他们', 'ta men', 1)];
      expect(wordsFound(more, 'IPHONE').map((w: WordRow) => w.text).join()).assertEqual('iPhone');
      expect(wordsFound(more, "men").map((w: WordRow) => w.text).join()).assertEqual('我们的,他们');
      expect(wordsFound(more, 'tamen').map((w: WordRow) => w.text).join()).assertEqual('他们');
      expect(wordsFound([row('他们', 'ta men', 1), row('们', 'men', 1)], 'men').map((w: WordRow) => w.text).join()).assertEqual('们,他们');
      expect(wordDetail(rows[1], LEARNED)).assertEqual('wo men · 打过 3 次');
      // learned with its count rounded to 0: once at least, as Android's coerceAtLeast(1)
      expect(wordDetail(row('你好', 'ni hao', 0.2), LEARNED)).assertEqual('ni hao · 打过 1 次');
      // an added one shows no count, whatever the engine has counted
      expect(wordDetail(rows[1], ADDED)).assertEqual('wo men');
      expect(removalAsked(LEARNED, 1)).assertEqual('删除这 1 个词？');
      expect(removalAsked(BLOCKED, 2)).assertEqual('恢复显示这 2 个词？');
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
      expect(listStatus(new WordLists(), ops, 1)).assertEqual('还没用键盘打过字：打几个字再回来；1 项改动下次打开键盘时生效');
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
  });
}
