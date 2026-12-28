import { describe, expect, it } from '@ohos/hypium';
import {
  ALL, askedPhrase, chipName, FAVORITED, FOLDER, folderWrong, KEYLESS, keylessSaid, PanelAsk, phraseGone, phrasesImportSaid, phrasesOn, phraseSaid, putSaid, recentEmpty, recentKeeps, shelfOf, takesPlace, UNFILED
} from '../main/ets/common/QuickPhrases';
import { notWhole } from '../main/ets/common/ClipTake';
import { linesOf } from '../main/ets/common/Lines';
import { CLIPBOARD_PAGE, HOME_PAGE, PHRASES_PAGE, THEMES_PAGE } from '../main/ets/common/InputMethods';
import { SCHEMES_PAGE } from '../main/ets/common/OpenedFiles';
import { keypadKey } from '../main/ets/ime/KeyRules';
import { QuickRow, rowsAt, rowsUpTo } from '../main/ets/ime/QuickRows';
import { CLIPBOARD_LIMIT, CLIPBOARD_ON, CLIPBOARD_UNLIMITED, Settings, settingsAfter } from '../main/ets/common/Settings';
import { Getter } from '../main/ets/common/SettingsFiles';
import { preferences } from '@kit.ArkData';
import type { ImportedPhrases, QuickPhrase, QuickPhraseList } from 'libyoumo_ohos.so';

function p(key: string, content: string, note: string, folder: string): QuickPhrase {
  return { key: key, content: content, note: note, folder: folder, variables: false };
}

function imported(added: number, duplicates: number, tooLong: number, badKey: number, keyless: number,
  overLimit: number): ImportedPhrases {
  return { added: added, duplicates: duplicates, tooLong: tooLong, badKey: badKey, keyless: keyless, overLimit: overLimit };
}

export default function quickPhrasesTest() {
  describe('quickPhrases', () => {
    const list: QuickPhraseList = {
      entries: [p('dz', '北京', '地址', '家'), p('', '百度', '网址', ''), p('Mail', 'me@x.com', '', '')],
      folders: ['家'], off: []
    };
    const keys = (shelf: string, query: string): string =>
      phrasesOn(list, shelf, query).map((e: QuickPhrase) => e.content).join('|');

    it('wordsBreakIntoLinesNoWiderThanTheRoom', 0, () => {
      expect(JSON.stringify(linesOf([40, 40, 30, 200, 50, 50, 1], 100))).assertEqual('[[0,1],[2],[3],[4,5],[6]]');
      expect(linesOf([], 100).length).assertEqual(0);
    });

    it('aShelfListsItsPhrasesAndTheSearchReadsKeyNoteAndContent', 0, () => {
      expect(keys(ALL, '')).assertEqual('北京|百度|me@x.com');
      expect(keys(UNFILED, '')).assertEqual('百度|me@x.com');
      expect(keys(KEYLESS, '')).assertEqual('百度');
      expect(keys(`${FOLDER}家`, '')).assertEqual('北京');
      expect(keys(ALL, ' mail ')).assertEqual('me@x.com');
      expect(keys(ALL, '址')).assertEqual('北京|百度');
    });

    // @Uat("QU-320")
    it('phrasesWithoutAKeywordSayWhy', 0, () => {
      expect(keylessSaid(0)).assertEqual('');
      expect(keylessSaid(2).startsWith('有 2 条没有关键词，')).assertTrue();
    });

    it('aShelfGoneIsAll', 0, () => {
      expect(shelfOf(list, `${FOLDER}家`)).assertEqual(`${FOLDER}家`);
      expect(shelfOf(list, `${FOLDER}无`)).assertEqual(ALL);
      expect(shelfOf({ entries: [], folders: [], off: [] }, KEYLESS)).assertEqual(ALL);
    });

    it('whatIsSaidIsAndroids', 0, () => {
      expect(phraseSaid('key', p('', 'x', '', ''))).assertEqual('关键词不能为空');
      expect(phraseSaid('content', p('a', '', '', ''))).assertEqual('内容不能为空');
      expect(phrasesImportSaid(imported(0, 0, 0, 0, 0, 0))).assertEqual('这个文件里没有快速输入：每行是关键词、空格、内容');
      expect(phrasesImportSaid(imported(2, 1, 0, 0, 0, 0))).assertEqual('导入 2 条，跳过 1 条重复');
      expect(phrasesImportSaid(imported(2, 1, 3, 0, 0, 0))).assertEqual('导入 2 条，跳过 1 条重复、3 条超过 5000 字');
    });

    it('anAskTakesANumberAndTrueAlone', 0, () => {
      expect(new PanelAsk('1', 'true').clip).assertUndefined();
      expect(new PanelAsk(undefined, 'true').add).assertFalse();
      expect(new PanelAsk(3, true).clip).assertEqual(3);
      // the folder the keyboard's list showed: a name alone
      expect(new PanelAsk(undefined, true, undefined, '工作').folder).assertEqual('工作');
      expect(new PanelAsk(undefined, true, undefined, 3).folder).assertUndefined();
      const edited = new PanelAsk(undefined, undefined, undefined, undefined, '你好', 'nh');
      expect(`${edited.key} ${edited.phrase}`).assertEqual('nh 你好');
    });

    // @Uat("ST-653")
    it('aPageAskedForTakesThePlaceOfOneWithNothingToLose', 0, () => {
      expect(takesPlace(CLIPBOARD_PAGE, false)).assertTrue();
      expect(takesPlace(PHRASES_PAGE, false)).assertTrue();
      expect(takesPlace(CLIPBOARD_PAGE, true)).assertFalse();
      expect(takesPlace(HOME_PAGE, false)).assertFalse();
      // a file opened on the page already on top; 我的双拼方案 with a name or a text half typed stays under it
      expect(takesPlace(SCHEMES_PAGE, false, true)).assertTrue();
      expect(takesPlace(SCHEMES_PAGE, true, true)).assertFalse();
      expect(takesPlace(SCHEMES_PAGE, false)).assertFalse();
      // what the last page that takes text said is not this one's
      expect(takesPlace(THEMES_PAGE, true, true)).assertTrue();
    });

    it('recentSaysWhyItKeepsNothing', 0, () => {
      expect(recentEmpty(0, true)).assertContain('上限是 0');
      expect(recentEmpty(30, true)).assertContain('会记在这里');
      expect(recentEmpty(30, false)).assertContain('右上角的「粘贴」');
    });

    it('aPhraseIsSaidDeletedOnlyOfAListThatRead', 0, () => {
      expect([phraseGone(true, undefined), phraseGone(false, undefined), phraseGone(true, p('dz', '北京', '家', ''))].join())
        .assertEqual('true,false,false');
    });

    it('thePhraseAskedForIsTheOneWithItsNote', 0, () => {
      const two = [p('dz', '北京', '家', ''), p('dz', '北京', '公司', '')];
      expect(askedPhrase(two, new PanelAsk(undefined, undefined, undefined, undefined, '北京', 'dz', '公司'))?.note).assertEqual('公司');
      expect(askedPhrase(two, new PanelAsk(undefined, undefined, undefined, undefined, '北京', 'dz', '家'))?.note).assertEqual('家');
      expect(askedPhrase(two, new PanelAsk(undefined, undefined, undefined, undefined, '北京', 'dz'))).assertUndefined();
    });

    it('aNewClipIsAddedByTheLimitReadOrNotAtAll', 0, () => {
      const s = new Settings();
      s.clipboardOn = true;
      s.clipboardLimit = 60;
      expect(recentKeeps(s)).assertUndefined();
      s.appOk = true;
      expect(recentKeeps(s)).assertEqual(60);
      s.clipboardLimit = 0;
      expect(recentKeeps(s)).assertUndefined();
      s.clipboardLimit = 60;
      s.clipboardOn = false;
      expect(recentKeeps(s)).assertUndefined();
    });

    it('theHistoryTurnedOffIsOffThoughTheKeyboardsFileDoesNotRead', 0, () => {
      const last = new Settings();
      last.appOk = true;
      last.imeOk = true;
      last.clipboardOn = true;
      const read = new Settings();
      read.appOk = true;
      expect(settingsAfter(last, read).clipboardOn).assertFalse();
    });

    it('aNumberBoardsDigitIsAKeypadsInQuickInput', 0, () => {
      expect(keypadKey('2')).assertEqual('keypad:2');
      expect(keypadKey('.')).assertEqual('.');
    });

    it('settingsNotReadRecordNothingButAFavouriteStillGoesBackToTheRecent', 0, () => {
      const last = new Settings();
      last.appOk = true;
      last.clipboardOn = true;
      const s = settingsAfter(last, new Settings());
      expect(s.clipboardOn).assertFalse();
      expect(s.clipboardSet).assertTrue();
      const off: Getter = (k: string, d: preferences.ValueType): preferences.ValueType => k === CLIPBOARD_ON ? false : d;
      expect(Settings.from(off, off).clipboardSet).assertFalse();
    });

    // @Uat("TB-436", "TB-437", "TB-438")
    it('whatIsSaidOfTheClipboardsFolders', 0, () => {
      expect(['added', 'sensitive', 'moved', 'out', 'already', 'gone', 'full', 'no_folder'].map((s: string) => putSaid(s, '家')).join())
        .assertEqual('已收藏到「家」,已收藏到「家」（敏感内容不进备份）,已移到「家」,已移出分类,已在收藏里,这一条已经删除,收藏已经满了,没有这个分类了');
      expect(['there', 'reserved', 'invalid', 'made', 'added', 'renamed', 'gone'].map((s: string) => folderWrong({ said: s, name: '链接' })).join('|'))
        .assertEqual('已经有这个分类了|「链接」是固定的分类，换个名字|分类名不能为空，最多 20 个字||||');
      expect(FAVORITED['sensitive']).assertEqual('已收藏（敏感内容不进备份）');
      const names = [['All', '', 0], ['Folder', '家', 0], ['Kind', '', 1], ['Kind', '', 4], ['New', '', 0]]
        .map((c: (string | number)[]) => chipName({ what: c[0] as string, folder: c[1] as string, kind: c[2] as number }));
      expect(names.join()).assertEqual('全部,家,号码,地址,＋');
    });

    it('aTextHalfInIsNotSaidToBeOut', 0, () => {
      expect(notWhole('some')).assertEqual('只上屏了前一部分');
      expect(notWhole('none')).assertEqual('没能上屏');
    });

    it('theClipboardsSettingsAreOffUntilRead', 0, () => {
      const of = (key: string, value: preferences.ValueType): Settings => {
        const app: Getter = (k: string, d: preferences.ValueType): preferences.ValueType => k === key ? value : d;
        return Settings.from(app, app);
      };
      expect(new Settings().clipboardOn).assertFalse();
      expect(of('', 0).clipboardOn).assertTrue();
      expect(of(CLIPBOARD_ON, false).clipboardOn).assertFalse();
      expect(of('', 0).clipboardLimit).assertEqual(10);
      expect(of(CLIPBOARD_LIMIT, 0).clipboardLimit).assertEqual(0);
      expect(of(CLIPBOARD_LIMIT, -3).clipboardLimit).assertEqual(10);
      expect(of(CLIPBOARD_LIMIT, 1e12).clipboardLimit).assertEqual(CLIPBOARD_UNLIMITED);
    });

    // the folder's places crossed with another's, a second batch read on: each run not known yet is one read
    it('aFoldersRowsAreReadARunAtATime', 0, () => {
      const reads: string[] = [];
      const read = (from: number, many: number): QuickRow[] => {
        reads.push(`${from}+${many}`);
        const words: QuickRow[] = [];
        // the list ends at its 12th
        for (let n = from; n < Math.min(from + many, 12); n++) {
          words.push({ index: n, text: `t${n}`, hint: `n${n}` });
        }
        return words;
      };
      const said = (rows: QuickRow[]): string => rows.map((r: QuickRow) => `${r.index}:${r.text}${r.hint}`).join(' ');
      const first = rowsAt([0, 1, 4, 6], [], read);
      expect(said(first)).assertEqual('0:t0n0 1:t1n1 4:t4n4 6:t6n6');
      expect(reads.join(' ')).assertEqual('0+2 4+1 6+1');
      reads.splice(0, reads.length);
      const more = rowsAt([0, 1, 4, 6, 7, 8, 11, 12], first, read);
      expect(said(more)).assertEqual('0:t0n0 1:t1n1 4:t4n4 6:t6n6 7:t7n7 8:t8n8 11:t11n11 12:');
      expect(reads.join(' ')).assertEqual('7+2 11+2');
      expect(rowsAt([], first, read).length).assertEqual(0);
    });

    it('scrolledOnEachRowOfTheWholeListIsReadOnce', 0, () => {
      let read = 0;
      let rows: QuickRow[] = [];
      for (let many = 100; many <= 2000; many += 100) {
        rows = rowsUpTo(many, rows, (from: number, more: number) => {
          read += more;
          return Array.from(new Array<number>(more).keys()).map((i: number): QuickRow => ({ index: from + i, text: '', hint: '' }));
        });
      }
      expect(read).assertEqual(2000);
      expect(rows.length === 2000 && rows.every((r: QuickRow, i: number) => r.index === i)).assertTrue();
      // the list's end
      expect(rowsUpTo(2100, rows, () => []).length).assertEqual(2000);
    });
  });
}
