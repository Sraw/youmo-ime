import { describe, expect, it } from '@ohos/hypium';
import { baseDetected, baseRefusedSaid, importTargets, keptName, offersBase, PickedForBase, rowSummary, wholeImport } from '../main/ets/common/BaseDictionaries';

function refused(reason: string): PickedForBase {
  return { outcome: 'refused', reason: reason, message: 'm', rime: false, words: 0, guessed: 0, unguessed: 0, unread: 0 };
}

export default function baseDictionariesTest() {
  describe('BaseDictionaries', () => {
    it('keeps a dictionary under its name without the extension, Rime\'s without .dict.yaml', 0, () => {
      expect(keptName('/x/搜狗 计算机.scel')).assertEqual('搜狗 计算机');
      expect(keptName('luna_pinyin.dict.yaml')).assertEqual('luna_pinyin');
      expect(keptName('a.b.txt')).assertEqual('a.b');
    });

    it('offers the base only the kinds it takes, named', 0, () => {
      expect(offersBase('a.txt')).assertTrue();
      expect(offersBase('a.DICT')).assertTrue();
      expect(offersBase('a.dict.yaml')).assertTrue();
      expect(offersBase('a.csv')).assertFalse();
      expect(offersBase('.txt')).assertFalse();
      expect(offersBase('.hidden.txt')).assertFalse();
    });

    it('says why as Android does', 0, () => {
      expect(baseRefusedSaid(refused('TOO_MANY'), 'a.txt')).assertEqual('格式不支持：词太多，超过输入法能放下的');
      expect(baseRefusedSaid(refused('TAKEN'), 'a.txt')).assertEqual('词库已存在');
      expect(baseRefusedSaid(refused('EMPTY'), 'a.txt')).assertEqual('a.txt 里没有本输入法能读的词');
      expect(baseRefusedSaid(refused('IO'), 'a.txt')).assertEqual('没能读出文件：m');
    });

    it('describes what was read and lists on and off', 0, () => {
      const p: PickedForBase = { outcome: 'words', reason: '', message: '', rime: true, words: 9, guessed: 2, unguessed: 1, unread: 0 };
      expect(baseDetected(p)).assertEqual('Rime 词库 · 9 个词 · 其中 2 个词的拼音按词库推出 · 1 个词推不出拼音（并入基础词库时跳过）');
      expect(rowSummary({ name: 'a', on: false, words: 3 })).assertEqual('已关闭 · 3 个词');
      expect(rowSummary({ name: 'a', on: true, words: 3, missing: 'unreadable' }))
        .assertEqual('已开启 · 文件损坏，并入了 3 个词，可能不全：删掉后重新导入');
      expect(rowSummary({ name: 'a', on: true, words: 0, missing: 'unreadable' }))
        .assertEqual('已开启 · 读不了，没有并入：删掉后重新导入');
      expect(rowSummary({ name: 'a', on: true, words: 9, missing: 'unconverted' }))
        .assertEqual('已开启 · 没转换成（手机空间不够？）：腾出空间后重新打开这一页');
    });

    it('asks where a file goes, the user dictionary alone where the base has its name or does not take it', 0, () => {
      expect(importTargets('专业词库.scel', ['别的'])).assertEqual('ask');
      expect(importTargets('/x/专业词库.txt', ['专业词库'])).assertEqual('clash');
      expect(importTargets('luna_pinyin.dict.yaml', ['luna_pinyin'])).assertEqual('clash');
      expect(importTargets('youmo-words.fxlb', [])).assertEqual('user');
      expect(importTargets('.txt', [])).assertEqual('user');
    });

    it('an import that does not compile leaves no dictionary behind', 0, async () => {
      const did: string[] = [];
      const run = async (kept: PickedForBase, compiles: boolean): Promise<string> => {
        did.length = 0;
        const end = await wholeImport(async () => kept, async () => {
          did.push('compile');
          if (!compiles) {
            throw new Error('no space');
          }
          return '';
        }, async () => {
          did.push('drop');
          return true;
        }).then((p: PickedForBase) => p.outcome, (e: Error) => e.message);
        return `${did.join()} ${end}`;
      };
      const words = refused('');
      words.outcome = 'words';
      expect(await run(words, true)).assertEqual('compile words');
      expect(await run(words, false)).assertEqual('compile,drop no space');
      expect(await run(refused('TAKEN'), true)).assertEqual(' refused');
    });
  });
}
