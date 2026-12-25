import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { util } from '@kit.ArkTS';
import {
  MenuLine, schemeAddReady, schemeDelete, schemeKeep, SchemeRow, schemeRows, schemeText, syllableKey
} from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase, present } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { codeSyllables } from '../../../main/ets/ime/OverApp';
import {
  ENABLED_METHODS, ENGLISH, PINYIN, SHUANGPIN, SHUANGPIN_SCHEME, storedAs, STROKE, TABLE_SETTINGS, TableSettings, WUBI_VERSION
} from '../../../main/ets/common/InputMethods';
import { PINYIN_KEYBOARD, SHUANGPIN_KEYBOARD } from '../../../main/ets/common/Layouts';
import { schemeRemoved } from '../../../main/ets/common/Schemes';
import { KeyNode } from '../../../main/ets/ime/scene/SceneBytes';

const ERBI = 'engine-erbi';
const WUBI = 'engine-wubi';
// strokes in shares of the letters' area, as uat/scripts/hw_strokes.py's
const REN = [[0.55, 0.12, 0.5, 0.45, 0.28, 0.86], [0.5, 0.45, 0.82, 0.86]];
const DA = [[0.18, 0.4, 0.82, 0.4], [0.5, 0.12, 0.48, 0.5, 0.24, 0.86], [0.5, 0.5, 0.82, 0.86]];
// 六's first stroke is a tap
const LIU = [[0.5, 0.12], [0.14, 0.4, 0.86, 0.4], [0.4, 0.55, 0.2, 0.88], [0.6, 0.55, 0.82, 0.86]];
const ZHU = [[0.2, 0.3, 0.8, 0.3], [0.26, 0.58, 0.74, 0.58], [0.5, 0.3, 0.5, 0.88], [0.14, 0.9, 0.86, 0.9]];

function settings(...pairs: [string, preferences.ValueType][]): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>(pairs);
}

function taps(h: KeyboardHarness, keys: string[]): void {
  for (const k of keys) {
    h.tap(k);
    h.settle();
  }
}

// the labels of the keys as they are drawn, a row a line, each row from the left
function labels(h: KeyboardHarness): string[] {
  const at: Map<number, KeyNode[]> = new Map();
  h.scene().keys.forEach((k: KeyNode) => {
    const top = Math.round(k.bounds.top);
    at.set(top, (at.get(top) ?? []).concat(k));
  });
  return Array.from(at.keys()).sort((a: number, b: number) => a - b).map((top: number) => (at.get(top) ?? [])
    .sort((a: KeyNode, b: KeyNode) => a.bounds.left - b.bounds.left).map((k: KeyNode) => k.label ?? k.id).join(' '));
}

// a page of candidates, as the cases' 第一页
const PAGE = 7;

// the word among the first [most] the engine lists: what the field then holds, or why not
function pick(h: KeyboardHarness, field: FakeField, word: string, most: number = 60): string {
  const words = Typing.candidatesFrom(0, most).words;
  const at = words.indexOf(word);
  if (at < 0) {
    return `${word} not in ${words.slice(0, 10).join(',')}`;
  }
  Typing.pick(at, word);
  h.settle();
  return field.text;
}

function takeSyllable(h: KeyboardHarness, syllable: string): void {
  Typing.key(syllableKey(Typing.shown.syllables.indexOf(syllable), Typing.shown.syllablesId) ?? '');
  h.settle();
}

// the board private use area's codes stand for groups of letters: none may reach the field
function ownCodes(text: string): boolean {
  return /[\uE000-\uF8FF]/.test(text);
}

// a stroke drawn by a finger on the keys from [first] to [last], corner to corner, [points] x, y in shares of them
function draw(h: KeyboardHarness, points: number[], first: string = 'q', last: string = 'm', side: string = 'p'): void {
  const left = h.key(first).hit.bounds.left;
  const right = h.key(side).hit.bounds.right;
  const top = h.key(first).hit.bounds.top;
  const bottom = h.key(last).hit.bounds.bottom;
  const at = (i: number): number[] => [left + (right - left) * points[i], top + (bottom - top) * points[i + 1]];
  const fingers = present(h.acts.fingers, 'fingers');
  let p = at(0);
  h.acts.beforeDown(0);
  fingers.down({ id: 700, x: p[0], y: p[1] }, h.clock.now(), [700]);
  for (let i = 2; i < points.length; i += 2) {
    const to = at(i);
    for (let n = 1; n <= 10; n++) {
      h.clock.advance(12);
      fingers.moved([{ id: 700, x: p[0] + (to[0] - p[0]) * n / 10, y: p[1] + (to[1] - p[1]) * n / 10 }], [], h.clock.now());
    }
    p = to;
  }
  h.clock.advance(12);
  fingers.up({ id: 700, x: p[0], y: p[1] }, h.clock.now());
  h.settle();
}

function writes(h: KeyboardHarness): void {
  if (!Typing.shown.handwriting) {
    Typing.flipHandwriting();
  }
  h.settle();
}

export default function methodsHarnessTest() {
  describe('MethodsHarness', () => {
    // @Uat("EN-09")
    it('aSentencesFirstLetterIsACapital', 0, async () => harnessCase('MethodsHarness/aSentencesFirstLetterIsACapital', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['english_auto_caps', true], [ENABLED_METHODS, JSON.stringify([ENGLISH])]));
      const lit = h.acts.shift;
      const face = h.key('h').label;
      taps(h, ['h', 'i']);
      const after = h.acts.shift;
      taps(h, ['space', 'period']);
      const again = h.acts.shift;
      taps(h, ['o', 'k', 'space']);
      h.close();
      expect(`${lit} ${face} ${after} ${again}`).assertEqual('once H none once');
      expect(field.text.trimEnd()).assertEqual('Hi. Ok');
    }));
    // @Uat("EN-61")
    it('backFromAPanelASentenceStillStartsWithACapital', 0,
      async () => harnessCase('MethodsHarness/backFromAPanelASentenceStillStartsWithACapital', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['english_auto_caps', true], [ENABLED_METHODS, JSON.stringify([ENGLISH])]));
        h.acts.openPanel('Emoji');
        h.acts.showLayout('Text');
        const back = h.acts.shift;
        h.acts.showLayout('Symbol');
        h.acts.closeSymbols();
        const symbols = h.acts.shift;
        taps(h, ['h', 'i']);
        h.acts.openPanel('Emoji');
        h.settle();
        h.acts.showLayout('Text');
        const inWord = h.acts.shift;
        h.acts.showLayout('Symbol');
        h.acts.closeSymbols();
        const inWordAgain = h.acts.shift;
        h.close();
        expect(`${back} ${symbols} ${inWord} ${inWordAgain}`).assertEqual('once once none none');
        expect(field.text).assertEqual('Hi');
      }));
    // @Uat("PY-84", "PY-91", "PY-93")
    it('theFourteenKeysAndEnglishsOwn', 0, async () => harnessCase('MethodsHarness/theFourteenKeysAndEnglishsOwn', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([PINYIN_KEYBOARD, 'Keys14']));
      const fourteen = labels(h).slice(0, 3);
      const bottom = h.scene().keys.slice(-7).map((k: KeyNode) => k.id).join(' ');
      const corners = ['r1c1', 'r1c5', 'r2c1', 'r2c5', 'r3c1', 'r3c2', 'r3c3', 'r3c4'].map((id: string) => {
        const key = h.key(id);
        return h.acts.firstShown(key, present(h.acts.firstOf(key), id));
      }).join('');
      taps(h, ['lang']);
      const english = `${Typing.shown.im === ENGLISH} ${h.key('q').id} ${h.scene().keys.length}`;
      taps(h, ['lang']);
      const back = labels(h)[0];
      h.switchField(new FakeField(inputMethodEngine.PATTERN_PASSWORD));
      const password = labels(h).slice(0, 3).join(' / ');
      const url = new FakeField(inputMethodEngine.PATTERN_URI);
      h.switchField(url);
      const share = (h.key('space').bounds.right - h.key('space').bounds.left) / h.acts.pxWidth;
      taps(h, ['r3c3', 'r1c4', 'domain']);
      const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
      h.switchField(email);
      taps(h, ['r3c3', 'r1c4', 'at']);
      h.close();
      expect(fourteen.join(' / ')).assertEqual('QW ER TY UI OP / AS DF GH JK L / 分词 ZX CV BN M backspace');
      expect(bottom).assertEqual('symbols numbers comma space period lang enter');
      expect(corners).assertEqual('1560～！@？');
      expect(english.startsWith('true q')).assertTrue();
      expect(back).assertEqual('QW ER TY UI OP');
      expect(password.toLowerCase()).assertEqual('q w e r t y u i o p / a s d f g h j k l / shift z x c v b n m backspace');
      expect(share >= 0.15).assertTrue();
      expect(/^[a-z]+\.com$/.test(url.text)).assertTrue();
      expect(/^[a-z]+@$/.test(email.text)).assertTrue();
    }));
    // @Uat("PY-86")
    it('theCodeRowsSyllablesOnFourteenKeys', 0, async () => harnessCase('MethodsHarness/theCodeRowsSyllablesOnFourteenKeys',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings([PINYIN_KEYBOARD, 'Keys14']));
        const idle = codeSyllables(Typing.shown).length;
        taps(h, ['r3c3', 'r1c4']);
        const row = codeSyllables(Typing.shown);
        const before = h.preedit();
        takeSyllable(h, 'ni');
        const taken = h.preedit().replace('|', '');
        const words = Typing.shown.candidates.slice(0, 3);
        const next = codeSyllables(Typing.shown).includes('ni');
        taps(h, ['backspace']);
        const back = `${h.preedit() === before} ${codeSyllables(Typing.shown).includes('ni')}`;
        h.close();
        expect(idle).assertEqual(0);
        expect(row.includes('ni') && row.includes('bu')).assertTrue();
        expect(taken).assertEqual('ni');
        expect(words.includes('你')).assertTrue();
        expect(next).assertFalse();
        expect(back).assertEqual('true true');
      }));
    // @Uat("SP-14")
    it('shuangpinOnEighteenKeysASentence', 0, async () => harnessCase('MethodsHarness/shuangpinOnEighteenKeysASentence', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
        [SHUANGPIN_KEYBOARD, 'Keys18'], [storedAs(SHUANGPIN_SCHEME), 'Xiaohe']));
      const face = labels(h).slice(0, 3).join(' / ');
      taps(h, ['r1c2', 'r1c6']);
      const row = codeSyllables(Typing.shown);
      // wo mf jb tm qu ii fj
      taps(h, ['r3c5', 'r2c3', 'r2c5', 'r3c4', 'r1c3', 'r3c5', 'r1c1', 'r1c5', 'r1c6', 'r1c6', 'r2c3', 'r2c5']);
      const text = pick(h, field, '我们今天去吃饭', PAGE);
      h.close();
      expect(face).assertEqual('Q WE RT Y U IO P / A SD FG H JK L / 分词 Z XC V BN M backspace');
      expect(row.includes('wo')).assertTrue();
      expect(text).assertEqual('我们今天去吃饭');
      expect(ownCodes(text)).assertFalse();
    }));
    // 自然码's BN and IO by their left edges and by their right ones
    // @Uat("PY-152")
    it('shuangpinOnEighteenKeysGoesByWhereAKeyIsTapped', 0, async () => harnessCase('MethodsHarness/shuangpinOnEighteenKeysGoesByWhereAKeyIsTapped', async () => {
      const ranks: number[][] = [];
      for (const across of [0.02, 0.98]) {
        const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
          [SHUANGPIN_KEYBOARD, 'Keys18'], [storedAs(SHUANGPIN_SCHEME), 'Ziranma']));
        // BN, IO
        ['r3c4', 'r1c6'].forEach((id: string) => h.tap(id, 40, across));
        h.settle();
        const words = Typing.candidatesFrom(0, 500).words;
        // one not listed ranks after all that are
        ranks.push(['比', '诺'].map((word: string) => words.includes(word) ? words.indexOf(word) : words.length));
        h.close();
      }
      // [比, 诺] by the left edges, then by the right ones
      const told = JSON.stringify(ranks);
      expect(`${told} ${ranks[0][0] < ranks[1][0] && ranks[1][1] < ranks[0][1]}`).assertEqual(`${told} true`);
    }));
    // @Uat("SP-15")
    it('shuangpinOnNineKeysASentence', 0, async () => harnessCase('MethodsHarness/shuangpinOnNineKeysASentence', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
        [SHUANGPIN_KEYBOARD, 'NineKeys'], [storedAs(SHUANGPIN_SCHEME), 'Ziranma']));
      const face = ['2', '3', '4', '5', '6', '7', '8', '9'].map((id: string) => h.key(id).label).join(' ');
      taps(h, ['9', '6']);
      const column = Typing.shown.syllables.includes('wo');
      const beside = codeSyllables(Typing.shown).length;
      taps(h, '635686784435'.split(''));
      const text = pick(h, field, '我们今天去吃饭', PAGE);
      h.close();
      expect(face.toUpperCase()).assertEqual('ABC DEF GHI JKL MNO PQRS TUV WXYZ');
      expect(column).assertTrue();
      expect(beside).assertEqual(0);
      expect(text).assertEqual('我们今天去吃饭');
      expect(ownCodes(text)).assertFalse();
    }));
    // @Uat("SP-27")
    it('aNewShuangpinIsXiaohe', 0, async () => harnessCase('MethodsHarness/aNewShuangpinIsXiaohe', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([PINYIN, ENGLISH, SHUANGPIN])]));
      Typing.chooseMethod(SHUANGPIN);
      h.settle();
      const said = Typing.shown.said;
      taps(h, ['n', 'i', 'h', 'c', 'space']);
      h.close();
      expect(field.text).assertEqual('你好');
      expect(said).assertEqual('');
      expect(Typing.shown.scheme).assertEqual('Xiaohe');
      expect(Array.from(SHUANGPIN_SCHEME.values).sort().join(' ')).assertEqual('Luan17 MS Shoudao Xiaohe Ziranma');
    }));
    // its ; a key, an edit in the app typed from the next field; its file gone, 小鹤 types and says so once
    // @Uat("SP-113", "SP-116")
    it('aSchemeOfTheUsersOwnTypes', 0, async () => harnessCase('MethodsHarness/aSchemeOfTheUsersOwnTypes', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
        [storedAs(SHUANGPIN_SCHEME), 'Sogou']), new Map<string, string>());
      const dir = h.engineDir();
      schemeAddReady(dir, 'Sogou');
      h.switchField(new FakeField());
      h.settle();
      const semicolon = h.scene().keys.some((k: KeyNode) => k.id === 'semicolon');
      taps(h, ['n', 'i', 'h', 'k', 'space']);
      const first = present(h.field, 'the field').text;
      const text = present(schemeText(dir, 'Sogou'), 'its text').replace('ao=K', 'ao=C');
      const kept = schemeKeep(dir, new util.TextEncoder().encodeInto(text), '搜狗', 'Sogou');
      h.switchField(new FakeField());
      h.settle();
      taps(h, ['n', 'i', 'h', 'c', 'space']);
      const edited = present(h.field, 'the field').text;
      schemeDelete(dir, 'Sogou');
      await h.put(storedAs(SHUANGPIN_SCHEME), 'own-0badf00d');
      h.switchField(new FakeField());
      h.settle();
      const said = Typing.shown.said;
      taps(h, ['n', 'i', 'h', 'c', 'space']);
      const standing = present(h.field, 'the field').text;
      const scheme = Typing.shown.scheme;
      h.close();
      expect(semicolon).assertTrue();
      expect(first).assertEqual('你好');
      expect(kept.error ?? '').assertEqual('');
      expect(edited).assertEqual('你好');
      expect(said).assertEqual('双拼方案「我的方案」读不出，暂用小鹤');
      expect(standing).assertEqual('你好');
      expect(scheme).assertEqual('Xiaohe');
    }));
    // the page reads the rows as it writes the setting, which adds a ready-made one still chosen
    // @Uat("SP-123")
    it('aReadyMadeSchemeInUseIsDeletedForGood', 0, async () => harnessCase('MethodsHarness/aReadyMadeSchemeInUseIsDeletedForGood',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])]));
        const dir = h.engineDir();
        let stored = 'Sogou';
        const own = () => schemeRows(dir, stored).filter((r: SchemeRow) => r.own);
        const row = own()[0];
        const kept = schemeRemoved(dir, row, (to: string) => {
          stored = to;
          own();
        });
        const left = own().length;
        h.close();
        expect(row.stored).assertEqual('Sogou');
        expect(row.inUse).assertTrue();
        expect(kept.error ?? '').assertEqual('');
        expect(stored).assertEqual('Xiaohe');
        expect(left).assertEqual(0);
      }));
    // 「拼」 in Shift's place, its other face while pinyin is looked up
    // @Uat("TBL-47")
    it('theLookUpKeyStaysOnTillPressedAgain', 0, async () => harnessCase('MethodsHarness/theLookUpKeyStaysOnTillPressedAgain',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([ERBI, ENGLISH, WUBI])]));
        const off = h.scene().keys.filter((k: KeyNode) => k.id === 'lookup' || k.id === 'shift').map((k: KeyNode) => k.id).join();
        taps(h, ['lookup']);
        const on = h.key('lookup-on').label;
        h.type('hao');
        const row = `${Typing.shown.aux}${h.preedit()}`;
        const at = Typing.shown.candidates.indexOf('好');
        const hint = Typing.shown.hints[at] ?? '';
        pick(h, field, '好');
        const stays = h.scene().keys.some((k: KeyNode) => k.id === 'lookup-on');
        h.type('ni');
        const text = pick(h, field, '你');
        taps(h, ['lookup-on']);
        const again = h.scene().keys.some((k: KeyNode) => k.id === 'lookup');
        h.type('wch');
        const code = `${Typing.shown.candidates[0]} ${Typing.shown.aux.includes('拼') || h.preedit().includes('拼')}`;
        const next = new FakeField();
        h.switchField(next);
        Typing.chooseMethod(WUBI);
        h.settle();
        const wubi = h.scene().keys.some((k: KeyNode) => k.id.startsWith('lookup'));
        h.close();
        expect(off).assertEqual('lookup');
        expect(on).assertEqual('拼');
        expect(row.includes('拼') && row.includes('hao')).assertTrue();
        expect(at >= 0 && hint.length > 0).assertTrue();
        expect(stays && again).assertTrue();
        expect(text).assertEqual('好你');
        expect(code).assertEqual('汪 false');
        expect(wubi).assertFalse();
      }));
    // @Uat("TBL-63")
    it('strokesTypeACharacterAndTheirTwoFacedKeys', 0, async () => harnessCase('MethodsHarness/strokesTypeACharacterAndTheirTwoFacedKeys',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([STROKE, ENGLISH])]));
        const faces = (): string => `${h.key('split').label} ${h.key('any').label}`;
        const idle = faces();
        taps(h, ['s']);
        const typing = faces();
        taps(h, ['z', 'h', 's']);
        const first = Typing.shown.candidates[0];
        taps(h, ['space', 'split', 'any']);
        const marks = field.text;
        taps(h, ['h', 's', 'reset']);
        const cleared = `${field.text === marks} ${h.preedit()}|${Typing.shown.predicting || Typing.shown.candidates.length === 0}`;
        taps(h, ['0']);
        const zero = field.text;
        taps(h, ['s', 'z', 'h', 's', '0']);
        h.close();
        expect(idle).assertEqual('、 *');
        expect(typing).assertEqual('分词 通配');
        expect(first).assertEqual('中');
        expect(marks).assertEqual('中、*');
        expect(cleared).assertEqual('true |true');
        expect(zero).assertEqual('中、*0');
        expect(field.text).assertEqual('中、*0中0');
      }));
    // @Uat("TBL-80")
    it('wubi98sKeyNamesAndCodes', 0, async () => harnessCase('MethodsHarness/wubi98sKeyNamesAndCodes', async () => {
      const field = new FakeField();
      const shown = TABLE_SETTINGS.find((t: TableSettings) => t.im === WUBI)?.labels;
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([WUBI, ENGLISH])],
        [storedAs(WUBI_VERSION), '98'], [storedAs(present(shown, 'labels')), 'Names']));
      const names = ['x', 'g', 'f', 'd'].map((id: string) => h.key(id).label).join('');
      h.type('trny');
      const first = Typing.shown.candidates[0];
      taps(h, ['space']);
      h.type('tgj');
      const year = Typing.candidatesFrom(0, 20).words.includes('年');
      await h.put(storedAs(WUBI_VERSION), '86');
      h.switchField(new FakeField());
      const old = h.key('x').label;
      h.type('trny');
      const oldFirst = Typing.shown.candidates[0] ?? '';
      h.close();
      expect(names).assertEqual('幺王土大');
      expect(first).assertEqual('我');
      expect(field.text.startsWith('我')).assertTrue();
      expect(year).assertTrue();
      expect(old).assertEqual('纟');
      expect(oldFirst === '我').assertFalse();
    }));
    // written on the letters by a finger, the keyboard whole under it: the character where the code is, not in the field
    // @Uat("HW-02")
    it('aCharacterWrittenOnTheLetters', 0, async () => harnessCase('MethodsHarness/aCharacterWrittenOnTheLetters', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const before = labels(h).join(' / ');
      writes(h);
      const after = labels(h).join(' / ');
      draw(h, REN[0]);
      await h.until(() => Typing.shown.candidates.length > 0, 10000);
      const early = `${Typing.shown.candidates.length > 0} ${field.text}`;
      draw(h, REN[1]);
      await h.until(() => Typing.shown.candidates.includes('人'), 10000);
      h.clock.advance(1500);
      h.settle();
      const written = `${h.preedit().replace('|', '')} ${field.text}|${Typing.ink?.written()}`;
      taps(h, ['space']);
      Typing.flipHandwriting();
      h.close();
      expect(after).assertEqual(before);
      expect(early).assertEqual('true ');
      expect(written.startsWith('人 |')).assertTrue();
      expect(field.text).assertEqual('人');
    }));
    // @Uat("HW-63")
    it('theStrokeKeysWriteACharacterThroughToTheField', 0, async () => harnessCase('MethodsHarness/theStrokeKeysWriteACharacterThroughToTheField',
      async () => {
        const field = new FakeField();
        // the pen's pause is ended by hand: the waits below move the clock too
        const h = await KeyboardHarness.typing(field, settings(['handwriting_pause', 'Slowest'],
          [ENABLED_METHODS, JSON.stringify([STROKE, ENGLISH])]));
        writes(h);
        await h.until(() => Typing.shown.writing, 5000);
        const nine = ['h', 's', 'p', 'n', 'z', 'any', 'split', 'comma', 'period'];
        const drawOn = (points: number[]): void => draw(h, points, 'h', 'period', 'p');
        const strokes = (): number => Typing.ink?.pad.strokes().length ?? 0;
        const idle = (): Promise<void> => h.until(() => !(Typing.ink?.busy() ?? false), 5000);
        const dots: string[] = [];
        for (const id of nine) {
          const f = h.press(id);
          h.clock.advance(40);
          h.lift(f, id);
          const one = strokes();
          taps(h, ['backspace']);
          await idle();
          dots.push(`${one}${strokes()}${h.preedit()}${field.text}`);
        }
        const write = async (word: string, points: number[][]): Promise<void> => {
          points.forEach((s: number[]) => drawOn(s));
          await h.until(() => Typing.shown.candidates.includes(word), 10000);
          h.clock.advance(2000);
          h.settle();
          await idle();
        };
        const texts: string[] = [];
        await write('大', DA);
        texts.push(`${h.preedit().replace('|', '')}|${field.text}`);
        taps(h, ['space']);
        texts.push(field.text);
        await write('六', LIU);
        taps(h, ['space']);
        texts.push(field.text);
        drawOn(DA[0]);
        drawOn(DA[1]);
        const two = strokes();
        taps(h, ['backspace']);
        // the key waits for the reading before it
        await h.until(() => strokes() < two, 1000);
        const one = strokes();
        taps(h, ['reset']);
        await idle();
        texts.push(`${two}${one}${strokes()}${h.preedit()}|${field.text}`);
        await write('大', DA);
        taps(h, ['reset']);
        await idle();
        texts.push(`${h.preedit()}|${field.text}`);
        Typing.flipHandwriting();
        h.close();
        expect(dots.join()).assertEqual(nine.map(() => '10').join());
        expect(texts.join(' ')).assertEqual('大| 大 大六 210|大六 |大六');
      }));
    // @Uat("HW-42")
    it('aTapOnTheLettersIsADot', 0, async () => harnessCase('MethodsHarness/aTapOnTheLettersIsADot', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      writes(h);
      draw(h, [0.5, 0.1]);
      const dot = `${field.text}|${/[a-z]/.test(h.preedit())}|${Typing.ink?.written()}`;
      ZHU.forEach((s: number[]) => draw(h, s));
      await h.until(() => Typing.shown.candidates.includes('主'), 10000);
      Typing.flipHandwriting();
      h.close();
      expect(dot).assertEqual('|false|true');
    }));
    // @Uat("HW-31")
    it('theCharacterWrittenLastIsBlockedFromItsMenu', 0, async () => harnessCase('MethodsHarness/theCharacterWrittenLastIsBlockedFromItsMenu',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        writes(h);
        const menuOf = (word: string): MenuLine[] => Typing.menu(Typing.shown.candidates.indexOf(word), word, false);
        ZHU.forEach((s: number[]) => draw(h, s));
        await h.until(() => Typing.shown.candidates.includes('主'), 10000);
        const first = menuOf('主').map((l: MenuLine) => l.label);
        h.clock.advance(1500);
        h.settle();
        REN.forEach((s: number[]) => draw(h, s));
        await h.until(() => Typing.shown.candidates.includes('人'), 10000);
        const menu = menuOf('人');
        const block = present(menu.find((l: MenuLine) => l.label === '屏蔽'), '屏蔽');
        Typing.menuAct(block.id);
        // it asks first: its own yes among the lines in its place
        Typing.menuAct(present(block.then.find((l: MenuLine) => l.label.includes('确定')), '确定').id);
        h.settle();
        const left = Typing.shown.candidates.slice();
        Typing.undoAct();
        h.settle();
        const back = Typing.shown.candidates.includes('人');
        Typing.flipHandwriting();
        h.close();
        expect(first.includes('屏蔽')).assertTrue();
        expect(`${left.length > 0} ${left.includes('人')}`).assertEqual('true false');
        expect(back).assertTrue();
      }));
    // @Uat("PY-39")
    it('aLetterMissedIsTypedWhereTheRowIsTapped', 0, async () => harnessCase('MethodsHarness/aLetterMissedIsTypedWhereTheRowIsTapped',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        h.type('nishiwozuixihunde');
        const row = h.preedit().replace('|', '');
        Typing.codeCursorTo(row.indexOf('hun') + 2);
        h.settle();
        const cursor = h.preedit();
        h.type('a');
        const code = h.preedit().replace('|', '');
        const best = Typing.shown.candidates[0];
        taps(h, ['space']);
        const text = field.text;
        h.close();
        expect(cursor.includes('hu|n')).assertTrue();
        expect(code.endsWith('xi huan de')).assertTrue();
        expect(best).assertEqual('你是我最喜欢的');
        expect(text).assertEqual('你是我最喜欢的');
      }));
    // @Uat("PY-100")
    it('aTapOnALettersHalfReadsItFirst', 0, async () => harnessCase('MethodsHarness/aTapOnALettersHalfReadsItFirst', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), settings([PINYIN_KEYBOARD, 'Keys14']));
      const fingers = present(h.acts.fingers, 'fingers');
      const tapHalf = (letter: string, moves: boolean): void => {
        const pair = present(h.scene().keys.find((k: KeyNode) => new RegExp(`^[A-Z] ?${letter}$|^${letter} ?[A-Z]$`).test(k.label ?? '')), letter);
        const b = pair.hit.bounds;
        const x = b.left + (b.right - b.left) * ((pair.label ?? '').startsWith(letter) ? 0.25 : 0.75);
        const y = (b.top + b.bottom) / 2;
        h.acts.beforeDown(0);
        fingers.down({ id: 700, x: x, y: y }, h.clock.now(), [700]);
        h.clock.advance(30);
        if (moves) {
          fingers.moved([{ id: 700, x: x + 2, y: y + 1 }], [], h.clock.now());
        }
        h.clock.advance(30);
        fingers.up({ id: 700, x: moves ? x + 2 : x, y: y }, h.clock.now());
        h.settle();
      };
      'NIHAO'.split('').forEach((c: string) => tapHalf(c, c === 'H'));
      const best = Typing.shown.candidates[0];
      const syllable = Typing.shown.syllables[0];
      h.close();
      expect(best).assertEqual('你好');
      expect(syllable).assertEqual('ni');
    }));
    // @Uat("TBL-11", "TBL-99")
    it('aTableWordTypedApartIsLearnedWithoutAWord', 0, async () => harnessCase('MethodsHarness/aTableWordTypedApartIsLearnedWithoutAWord',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([PINYIN, WUBI])]));
        Typing.chooseMethod(WUBI);
        h.settle();
        const at = (): number => {
          h.type('ggxa');
          const i = Typing.shown.candidates.indexOf('王红');
          taps(h, ['backspace', 'backspace', 'backspace', 'backspace']);
          return i;
        };
        const places = [at()];
        const said: string[] = [];
        for (let i = 0; i < 3; i++) {
          h.type('gggg');
          taps(h, ['space']);
          h.type('xa');
          taps(h, ['space']);
          h.clock.advance(2000);
          h.settle();
          said.push(Typing.shown.said ?? '');
          taps(h, ['comma']);
          h.switchField(new FakeField());
          places.push(at());
        }
        h.close();
        expect(places.join(' ')).assertEqual('-1 1 1 0');
        expect(said.join('')).assertEqual('');
      }));
  });
}
