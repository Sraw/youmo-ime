import { describe, expect, it } from '@ohos/hypium';
import { preferences } from '@kit.ArkData';
import { UIUtils } from '@kit.ArkUI';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { codeSyllables } from '../../../main/ets/ime/OverApp';
import { ENABLED_METHODS, SHUANGPIN, SHUANGPIN_SCHEME, storedAs } from '../../../main/ets/common/InputMethods';
import { syllableKey } from 'libyoumo_ohos.so';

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

// the keys' questions asked the moment the code line changes, inside a press before its typed(): a page whose monitor
// ran that soon would ask them there
let asking: KeyboardHarness | undefined = undefined;

function askAtOnce(): void {
  const h = asking;
  if (h !== undefined) {
    h.acts.letterKeys.chars(h.acts.shown.letters, h.scene().keys);
    h.acts.letterKeys.peek(h.acts.shown.letters, h.key('6'), h.clock.now());
  }
}

// 6644 at once on pinyin's nine keys, 连按 慢: what the code line reads
async function nineSlowRun(field: FakeField, asked: boolean): Promise<string> {
  const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'NineKeys'], ['t9_multi_tap', 'Slow']));
  if (asked) {
    asking = h;
    UIUtils.addMonitor(Typing.shown, 'preedit', askAtOnce, { isSynchronous: true });
  }
  try {
    taps(h, ['6', '6', '4', '4'], 10);
    return h.preedit().replace(/[ ']/g, '');
  } finally {
    if (asked) {
      UIUtils.clearMonitor(Typing.shown, 'preedit', askAtOnce);
      asking = undefined;
    }
    h.close();
  }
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
    // @Uat("SP-108")
    it('luan17sSyllablesBesideTheCode', 0, async () => harnessCase('BoardsHarness/luan17sSyllablesBesideTheCode', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN])],
        [storedAs(SHUANGPIN_SCHEME), 'Luan17']));
      taps(h, ['h', 'h']);
      const row = codeSyllables(Typing.shown);
      const code = h.preedit();
      Typing.key(syllableKey(Typing.shown.syllables.indexOf('pa'), Typing.shown.syllablesId) ?? '');
      h.settle();
      const taken = `${h.preedit()}:${codeSyllables(Typing.shown).join(' ')}:${Typing.shown.candidates.includes('花')}`;
      taps(h, ['backspace']);
      const back = h.preedit();
      h.close();
      // pinyin's nine keys have theirs in the column
      const nine = await KeyboardHarness.typing(new FakeField(), settings(['pinyin_keyboard', 'NineKeys']));
      taps(nine, ['6', '4']);
      const column = `${Typing.shown.syllables.length > 0}:${codeSyllables(Typing.shown).length}`;
      nine.close();
      expect(code).assertEqual('hua');
      expect(row[0]).assertEqual('hua');
      expect(`${row.slice(0, 3).sort().join(' ')} ${row.slice(3).join(' ')}`).assertEqual('ha hua pa h p H P');
      expect(taken).assertEqual('pa::false');
      expect(back).assertEqual('hua');
      expect(column).assertEqual('true:0');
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
    // @Uat("KB-173")
    // @From a42d77a68:uat/scripts/02-keyboard.py kb173
    it('zhuyinFullThenNineMultiTap', 0, async () => harnessCase('BoardsHarness/zhuyinFullThenNineMultiTap', async () => {
      const zhuyin = new FakeField();
      const h = await KeyboardHarness.typing(zhuyin, settings(['pinyin_keyboard', 'ZhuyinFull']));
      h.type('su3cl3');
      const c = Typing.shown.candidates.slice(0, 3);
      const picked = pick(h, zhuyin, '你好', 3);
      h.close();
      const nine = await nineSlowRun(new FakeField(), false);
      expect(c.includes('你好')).assertTrue();
      expect(picked).assertEqual('你好');
      expect(nine).assertEqual('nh');
    }));
    // a question of the letter keys (a rebuild's chars, a bubble's peek) between a press and its typed() leaves the
    // run going: 66 is still n
    it('aQuestionMidPressLeavesTheRun', 0, async () => harnessCase('BoardsHarness/aQuestionMidPressLeavesTheRun',
      async () => {
        expect(await nineSlowRun(new FakeField(), true)).assertEqual('nh');
      }));
    // @Uat("EN-37")
    // @From a42d77a68:uat/scripts/08-english.py en37
    it('englishWordInTheFieldWhileTyped', 0, async () => harnessCase('BoardsHarness/englishWordInTheFieldWhileTyped',
      async () => {
        const field = new FakeField();
        // no capital at the start, as uat.py's HarmonyOS baseline (typing's too) has it
        const h = await KeyboardHarness.typing(field);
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
    // 快速输入's keywords are letters: opened over the number pad or the symbols it shows the letters (九键's), which stay
    // once it ends; 123 within it is the pad again, kept as it ends
    // @Uat("QU-33")
    it('quickInputOverThePadShowsTheLetters', 0, async () => harnessCase('BoardsHarness/quickInputOverThePadShowsTheLetters',
      async () => {
        const seen: string[] = [];
        const boards: string[][] = [['QwertyKeys', 'numbers'], ['QwertyKeys', 'symbols'], ['NineKeys', 'numbers']];
        for (const b of boards) {
          const h = await KeyboardHarness.typing(new FakeField(),
            b[0] === 'NineKeys' ? settings(['pinyin_keyboard', 'NineKeys']) : settings());
          const shown = (): string => `${h.acts.shownBoard()}${Typing.shown.quick ? '+quick' : ''}`;
          const line: string[] = [];
          h.tap(b[1]);
          h.settle();
          line.push(shown());
          Typing.quickPhrase();
          h.settle();
          line.push(shown());
          h.tap('numbers');
          h.settle();
          line.push(shown());
          h.tap('backspace');
          h.settle();
          line.push(shown());
          h.tap('back');
          h.settle();
          Typing.quickPhrase();
          h.settle();
          h.tap('backspace');
          h.settle();
          line.push(shown());
          h.close();
          seen.push(line.join(' '));
        }
        expect(seen.join(' | ')).assertEqual('Number Text+quick Number+quick Number Text | ' +
          'Symbol Text+quick Number+quick Number Text | Number Nine+quick Number+quick Number Nine');
      }));
  });
}
