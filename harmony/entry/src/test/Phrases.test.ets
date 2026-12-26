import { describe, expect, it } from '@ohos/hypium';
import {
  escapeValue, FormSave, importSaid, keyTyped, ListSaves, phraseSwitched, MAX_PHRASES, phraseAt, PHRASES, phraseTyped, phraseEntry, phraseError, phraseOrder, PhraseItem, phrasesEdited, phrasesImported
} from '../main/ets/common/Phrases';
import { Getter, Settings } from '../main/ets/common/Settings';
import { preferences } from '@kit.ArkData';

function p(key: string, order: number, value: string): PhraseItem {
  return { key: key, order: order, value: value };
}

function texts(list: PhraseItem[]): string {
  return list.map((x: PhraseItem) => `${x.key},${x.order}=${x.value}`).join('|');
}

export default function phrasesTest() {
  describe('phrases', () => {
    it('rowShowsTheFirstLineUpToTwentyCharacters', 0, () => {
      expect(phraseEntry(p('dz', 1, '北京'), '北京', false)).assertEqual('dz,1=北京');
      expect(phraseEntry(p('ml', 1, '第一行\n第二行'), '第一行\n第二行', false)).assertEqual('ml,1="第一行\\n第二行"');
      expect(phraseEntry(p('long', -2, 'abcdefghijklmnopqrstuvwxyz'), 'abcdefghijklmnopqrstuvwxyz', false)).assertEqual('long,2=abcdefghijklm…');
      expect(phraseEntry(p('sj', 1, '#$fullhour'), '$fullhour', true)).assertEqual('sj,1=$fullhour · 变量');
      expect(escapeValue('a "b"\\')).assertEqual('"a \\"b\\"\\\\"');
      expect(escapeValue('北京')).assertEqual('北京');
    });

    // @Uat("WD-136")
    it('aPhraseTurnedOffStaysOffWhenEdited', 0, () => {
      const list = [p('bjs', -2, '北京市'), p('dz', 1, '家')];
      expect(texts(phrasesEdited(list, 0, phraseTyped(list[0], 'bjs', 2, '上海市')))).assertEqual('bjs,-2=上海市|dz,1=家');
      expect(phraseTyped(list[1], 'dz', 3, '家').order).assertEqual(3);
      expect(phraseTyped(undefined, 'xj', 1, '新').order).assertEqual(1);
    });

    it('aFormStaysUntilItIsSavedAndSavesOnceAtATime', 0, async () => {
      const form = new FormSave();
      let closed = 0;
      let saves = 0;
      let answer: (kept: boolean) => void = () => {};
      const save = (): Promise<boolean> => {
        saves++;
        return new Promise<boolean>((done: (kept: boolean) => void) => {
          answer = done;
        });
      };
      const close = (): void => {
        closed++;
      };
      const first = form.run(save, close);
      await form.run(save, close);
      expect(saves).assertEqual(1);
      expect(closed).assertEqual(0);
      answer(false);
      await first;
      expect(closed).assertEqual(0);
      const again = form.run(save, close);
      answer(true);
      await again;
      expect(saves).assertEqual(2);
      expect(closed).assertEqual(1);
    });

    it('aSaveClosesNoFormOpenedSince', 0, async () => {
      const form = new FormSave();
      const closed: string[] = [];
      const answers: ((kept: boolean) => void)[] = [];
      const save = (): Promise<boolean> => new Promise<boolean>((done: (kept: boolean) => void) => {
        answers.push(done);
      });
      form.opened();
      const first = form.run(save, () => {
        closed.push('first');
      });
      form.opened();
      const second = form.run(save, () => {
        closed.push('second');
      });
      expect(answers.length).assertEqual(2);
      answers[0](true);
      await first;
      expect(closed.join()).assertEqual('');
      answers[1](true);
      await second;
      expect(closed.join()).assertEqual('second');
    });

    it('aPhraseIsSwitchedBySignAndOneOnOrOffIsImportedOnce', 0, () => {
      expect(phraseSwitched(p('dz', 3, '北京'), false).order).assertEqual(-3);
      expect(phraseSwitched(p('dz', -3, '北京'), true).order).assertEqual(3);
      const done = phrasesImported([p('dz', -1, '北京')], [p('dz', 1, '北京')]);
      expect(done.added).assertEqual(0);
      expect(done.list.length).assertEqual(1);
    });

    it('keysAreLettersInLowerCaseAndOrdersNeverZero', 0, () => {
      expect(keyTyped("D'z1;x")).assertEqual('dzx');
      expect(phraseOrder('3')).assertEqual(3);
      expect(phraseOrder('-2')).assertEqual(-2);
      expect(phraseOrder('0')).assertEqual(1);
      expect(phraseOrder('')).assertEqual(1);
      expect(phraseOrder('2abc')).assertEqual(1);
      // Android's Int: ten digits up to its largest
      expect(phraseOrder('1000000000')).assertEqual(1000000000);
      expect(phraseOrder('2147483648')).assertEqual(1);
    });

    it('emptyKeyOrPhraseIsRefusedKeyFirst', 0, () => {
      expect(phraseError(' ', '')).assertEqual('输入码不能为空');
      expect(phraseError('dz', '')).assertEqual('短语不能为空');
      expect(phraseError('dz', ' ') === undefined).assertTrue();
    });

    it('editsReplaceAddAndRemoveInPlace', 0, () => {
      const list = [p('a', 1, 'A'), p('b', 1, 'B')];
      // the list read anew under the form, its phrase moved or gone
      expect(phraseAt([p('z', 1, 'Z')].concat(list), list[1])).assertEqual(2);
      expect(phraseAt([list[0]], list[1])).assertEqual(-1);
      expect(phraseAt(list, undefined)).assertEqual(-1);
      expect(texts(phrasesEdited(list, 0, p('c', 2, 'C')))).assertEqual('c,2=C|b,1=B');
      expect(texts(phrasesEdited(list, -1, p('c', 2, 'C')))).assertEqual('a,1=A|b,1=B|c,2=C');
      expect(texts(list)).assertEqual('a,1=A|b,1=B');
    });

    it('anImportAddsOnlyWhatIsNewUpToTheLimit', 0, () => {
      const list = [p('a', 1, 'A')];
      const done = phrasesImported(list, [p('a', 1, 'A'), p('b', 1, 'B'), p('b', 1, 'B')]);
      expect(texts(done.list)).assertEqual('a,1=A|b,1=B');
      expect(done.added).assertEqual(1);
      expect(importSaid(done)).assertEqual('导入了 1 条短语');
      const full: PhraseItem[] = [];
      for (let i = 0; i < MAX_PHRASES - 1; i++) {
        full.push(p('k', i + 1, `${i}`));
      }
      const over = phrasesImported(full, [p('x', 1, 'X'), p('y', 1, 'Y'), p('z', 1, 'Z')]);
      expect(over.added).assertEqual(1);
      expect(over.over).assertEqual(2);
      expect(importSaid(over)).assertEqual(`导入了 1 条短语；另有 2 条没导入：导入最多加到 ${MAX_PHRASES} 条`);
    });

    it('settingsReadThePhraseTextFromTheAppsFile', 0, () => {
      const values = new Map<string, preferences.ValueType>([[PHRASES, 'dz,1=北京\n']]);
      const get: Getter = (key: string, fallback: preferences.ValueType) => values.get(key) ?? fallback;
      expect(Settings.from(get, get).phrases).assertEqual('dz,1=北京\n');
      const none: Getter = (key: string, fallback: preferences.ValueType) => fallback;
      expect(Settings.from(none, none).phrases).assertEqual('');
    });

    it('a_failed_save_shows_the_list_before_it_again_unless_a_later_save_was_made', 0, async (done: Function) => {
      const saves = new ListSaves<string[]>();
      let shown: string[] = ['a'];
      const show = (l: string[]) => {
        shown = l;
      };
      let failed = false;
      await saves.save(shown, ['a', 'b'], show, () => Promise.reject(new Error('no'))).catch(() => {
        failed = true;
      });
      expect(failed).assertTrue();
      expect(shown.join()).assertEqual('a');
      let fail: (e: Error) => void = () => {};
      const first = saves.save(shown, ['a', 'c'], show, () => new Promise<void>((ok: () => void, no: (e: Error) => void) => {
        fail = no;
      }));
      await saves.save(shown, ['a', 'c', 'd'], show, () => Promise.resolve());
      fail(new Error('no'));
      await first.catch(() => {});
      expect(shown.join()).assertEqual('a,c,d');
      done();
    });
  });
}
