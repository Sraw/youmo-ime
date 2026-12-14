import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';

function settings(...pairs: [string, preferences.ValueType][]): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>(pairs);
}

function taps(h: KeyboardHarness, keys: string[], holdMs: number = 40): void {
  for (const k of keys) {
    h.tap(k, holdMs);
    h.settle();
  }
}

// the word picked where it is among the first [within]: what the field then holds, or why not
function pick(h: KeyboardHarness, field: FakeField, word: string, within: number): string {
  const at = Typing.shown.candidates.slice(0, within).indexOf(word);
  if (at < 0) {
    return `${word} not in ${Typing.shown.candidates.slice(0, within).join(',')}`;
  }
  Typing.pick(at, word);
  h.settle();
  return field.text;
}

// B0-英文 as uat.py's HarmonyDriver reaches it: 中/英 once
function english(h: KeyboardHarness): void {
  h.tap('lang');
  h.settle();
}

export default function boardsHarnessTest() {
  describe('BoardsHarness', () => {
    // @Uat("KB-169")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb169
    it('pinyinOnFourteenEighteenAndZhuyinNine', 0, async () => harnessCase('BoardsHarness/pinyinOnFourteenEighteenAndZhuyinNine',
      async () => {
        const said: string[] = [];
        const boards: string[][] = [['Keys14', 'r3c3 r1c4 r2c3 r2c1 r1c5'], ['Keys18', 'r3c4 r1c6 r2c4 r2c1 r1c6'],
          ['ZhuyinNine', 'r3c2 r2c4 r3c3 r3c3']];
        for (const b of boards) {
          const field = new FakeField();
          const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', b[0]]));
          taps(h, b[1].split(' '));
          said.push(`${b[0]} ${pick(h, field, '你好', 5)}`);
          h.close();
        }
        expect(said.join('; ')).assertEqual('Keys14 你好; Keys18 你好; ZhuyinNine 你好');
      }));
    // @Uat("KB-170")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb170
    it('englishNinePredicts', 0, async () => harnessCase('BoardsHarness/englishNinePredicts', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['english_keyboard', 'NineKeys']));
      english(h);
      taps(h, ['4', '6', '6', '3']);
      const four = Typing.shown.candidates.slice(0, 4).map((w: string) => w.toLowerCase());
      taps(h, ['7']);
      const first = Typing.shown.candidates[0] ?? '';
      const digits = first.toLowerCase().split('').map((c: string) =>
        ['abc', 'def', 'ghi', 'jkl', 'mno', 'pqrs', 'tuv', 'wxyz'].findIndex((l: string) => l.includes(c)) + 2).join('');
      taps(h, ['space']);
      const t = field.text;
      taps(h, ['4', '6', '6', '3', 'space'], 10);
      h.clock.advance(1000);
      h.settle();
      const fast = field.text.substring(t.length).trim().toLowerCase();
      h.close();
      expect(four.includes('good') && four.includes('home')).assertTrue();
      expect(digits).assertEqual('46637');
      expect(t.trim()).assertEqual(first);
      expect(fast === 'good' || fast === 'home').assertTrue();
    }));
    // @Uat("KB-174")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb174
    it('englishNineMultiTap', 0, async () => harnessCase('BoardsHarness/englishNineMultiTap', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field,
        settings(['english_keyboard', 'NineKeys'], ['t9_english_typing', 'MultiTap']));
      english(h);
      taps(h, ['4', '4', '3', '3'], 10);
      h.clock.advance(1000);
      h.settle();
      const t = field.text;
      h.close();
      expect(t.toLowerCase()).assertEqual('he');
    }));
    // @Uat("KB-317")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb317
    it('nineLettersOfAKey', 0, async () => harnessCase('BoardsHarness/nineLettersOfAKey', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['english_keyboard', 'NineKeys'],
        ['t9_english_typing', 'MultiTap'], ['t9_letters', 'abc,def,xyz,jkl,mno,pqrs,tuv,wxyz']));
      english(h);
      taps(h, ['4', '4'], 10);
      h.clock.advance(1000);
      h.settle();
      const t = field.text;
      h.close();
      expect(t.toLowerCase()).assertEqual('y');
    }));
    // @Uat("EN-37")
    // @From a42d77a68:uat/scripts/08-english.py en37
    it('englishWordInTheFieldWhileTyped', 0, async () => harnessCase('BoardsHarness/englishWordInTheFieldWhileTyped',
      async () => {
        const field = new FakeField();
        // the case is the word reaching the field as typed; FakeField's capitalizeMode is not one measured, and the
        // device's field took no capital
        const h = await KeyboardHarness.typing(field, settings(['english_auto_caps', false]));
        english(h);
        h.type('ok');
        h.clock.advance(500);
        h.settle();
        const typing = field.text;
        h.tap('space');
        h.settle();
        const after = field.text;
        h.close();
        expect(typing).assertEqual('ok');
        expect(after).assertEqual('ok ');
      }));
  });
}
