import { describe, expect, it } from '@ohos/hypium';
import { commonEdited, commonEntry, commonExportName, commonImported, commonImportSaid, CommonItem, commonKeys, commonProblem, SkippedItem } from '../main/ets/common/CommonWords';

function item(text: string, replacement: string): CommonItem {
  return { text: text, pinyin: 'mi\'zi', replacements: [replacement, '糸'], keys: ['mizi', 'mz'], fullOnly: true };
}

export default function commonWordsTest() {
  describe('commonWords', () => {
    it('aRowSaysItsReplacementsAndKeys', 0, () => {
      const w = item('米字', '米');
      expect(commonEntry(w)).assertEqual('米字 → 米、糸');
      expect(commonKeys(w)).assertEqual('mizi · mz（只在全拼 26 键）');
      w.fullOnly = false;
      expect(commonKeys(w)).assertEqual('mizi · mz');
    });

    it('anEditStaysInItsRowAndAnotherRowsWordIsRefused', 0, () => {
      const list = [item('一', '甲'), item('二', '乙')];
      const texts = (was: string | undefined, text: string): string =>
        commonEdited(list, was, item(text, '丙'))?.map((w: CommonItem) => w.text + w.replacements[0]).join() ?? 'listed';
      expect(texts('一', '三')).assertEqual('三丙,二乙');
      expect(texts('一', '一')).assertEqual('一丙,二乙');
      expect(texts(undefined, '三')).assertEqual('一甲,二乙,三丙');
      expect(texts(undefined, '二')).assertEqual('listed');
      expect(texts('一', '二')).assertEqual('listed');
    });

    it('anImportSaysItsCountsAndTheFirstReasons', 0, () => {
      const skipped: SkippedItem[] = [];
      for (let i = 1; i <= 8; i++) {
        skipped.push({ line: i, text: 'x'.repeat(30), problem: 'NO_PINYIN' });
      }
      const said = commonImportSaid({ list: [], added: 1, updated: 2, skipped: skipped, full: ['满'], passed: 30000 }).split('\n');
      expect(said[0]).assertEqual('新增 1 个，更新 2 个，跳过 30000 行');
      expect(said[1]).assertEqual(`第 1 行「${'x'.repeat(24)}」：找不到读音，请填写拼音`);
      expect(said.length).assertEqual(10);
      expect(said[9]).assertEqual('…');
      expect(commonImportSaid({ list: [], added: 0, updated: 0, skipped: [], full: ['满'], passed: 1 }))
        .assertEqual('新增 0 个，更新 0 个，跳过 1 行\n「满」：常用词已满 2000 个');
      expect(commonImported({ list: [], added: 1, updated: 2, skipped: [], full: [], passed: 0 })).assertEqual('新增 1 个，更新 2 个');
      expect(commonProblem('NO_PINYIN')).assertEqual('拼音和词对不上：每个字一个音节');
      expect(commonExportName(new Date(2026, 0, 2))).assertEqual('youmo-common-words-2026-01-02.txt');
    });
  });
}
