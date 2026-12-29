import { describe, expect, it } from '@ohos/hypium';
import { inputMethodEngine } from '@kit.IMEKit';
import { preferences } from '@kit.ArkData';
import { AddressOffer, ClipCard, MenuLine, syllableKey } from 'libyoumo_ohos.so';
import { FakeField } from './FakeField';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase, present } from './Strict';
import { Typing } from '../../../main/ets/ime/Typing';
import { ADDRESSES } from '../../../main/ets/ime/AddressOffers';
import { BAR_FOLD } from '../../../main/ets/ime/SumOffer';
import { CLIPBOARD } from '../../../main/ets/ime/ClipboardPanel';
import { OpenPopup } from '../../../main/ets/ime/KeyboardActs';
import { KEY_LISTS, SPACE_LONG_PRESS } from '../../../main/ets/common/Settings';
import { styleKey } from '../../../main/ets/common/StyleSettings';
import {
  ENABLED_METHODS, ENGLISH, SHUANGPIN, SHUANGPIN_SCHEME, storedAs, WUBI, WUBI_PINYIN
} from '../../../main/ets/common/InputMethods';
import { KeyNode } from '../../../main/ets/ime/scene/SceneBytes';

// held past the long press's 按多久才算长按
const HELD_MS = 600;
const SHUANGPIN_KEYBOARD = 'shuangpin_keyboard';
const NINE_PINYIN: [string, preferences.ValueType] = ['pinyin_keyboard', 'NineKeys'];
const NINE_ENGLISH: [string, preferences.ValueType] = ['english_keyboard', 'NineKeys'];

function settings(...pairs: [string, preferences.ValueType][]): Map<string, preferences.ValueType> {
  return new Map<string, preferences.ValueType>(pairs);
}

function taps(h: KeyboardHarness, keys: string[], holdMs: number = 40): void {
  for (const k of keys) {
    h.tap(k, holdMs);
    h.settle();
  }
}

function filled(text: string): FakeField {
  const f = new FakeField();
  f.text = text;
  f.start = text.length;
  f.end = text.length;
  return f;
}

function empty(h: KeyboardHarness, field: FakeField): void {
  field.clear();
  h.settle();
}

// a finger from the key's middle by [dx], [dy] px over [ms], any layout: h.swipe measures by q and w
function drag(h: KeyboardHarness, id: string, dx: number, dy: number, ms: number = 200): void {
  const b = h.key(id).hit.bounds;
  const x = (b.left + b.right) / 2;
  const y = (b.top + b.bottom) / 2;
  const fingers = present(h.acts.fingers, 'fingers');
  h.acts.beforeDown(0);
  fingers.down({ id: 900, x: x, y: y }, h.clock.now(), [900]);
  for (let i = 1; i <= 10; i++) {
    h.clock.advance(ms / 10);
    fingers.moved([{ id: 900, x: x + dx * i / 10, y: y + dy * i / 10 }], [], h.clock.now());
    h.settle();
  }
  fingers.up({ id: 900, x: x + dx, y: y + dy }, h.clock.now());
  h.settle();
}

function up(h: KeyboardHarness, id: string): void {
  const b = h.key(id).hit.bounds;
  drag(h, id, 0, (b.top - b.bottom) * 0.9);
}

function popupOf(h: KeyboardHarness): OpenPopup {
  return present(Array.from(h.acts.popups.values())[0], 'popup');
}

/**
 * [id] held till its popup opens, the finger then moved by [dx], [dy] px, or till [label] is the one under it, and
 * lifted: what the popup lists, and the one it was lifted on.
 */
function held(h: KeyboardHarness, id: string, dx: number, dy: number, label?: string): string[] {
  const b = h.key(id).hit.bounds;
  const x = (b.left + b.right) / 2;
  const y = (b.top + b.bottom) / 2;
  const fingers = present(h.acts.fingers, 'fingers');
  h.acts.beforeDown(0);
  fingers.down({ id: 901, x: x, y: y }, h.clock.now(), [901]);
  h.settle();
  h.clock.advance(HELD_MS);
  const popup = popupOf(h);
  const labels = popup.labels.slice();
  let at = [x + dx, y + dy];
  let from = [x, y];
  const go = (): string => {
    for (let i = 1; i <= 5; i++) {
      h.clock.advance(10);
      fingers.moved([{ id: 901, x: from[0] + (at[0] - from[0]) * i / 5, y: from[1] + (at[1] - from[1]) * i / 5 }], [], h.clock.now());
    }
    from = at;
    return labels[popup.open.picked() ?? -1] ?? 'none';
  };
  let on = go();
  if (label !== undefined) {
    const step = 8 * h.acts.density;
    for (let row = 0; row < 5 && on !== label; row++) {
      for (let n = 0; n < 24 && on !== label; n++) {
        at = [x + (n % 2 === 0 ? 1 : -1) * Math.ceil(n / 2) * step, y - row * 24 * h.acts.density];
        on = go();
      }
    }
  }
  fingers.up({ id: 901, x: at[0], y: at[1] }, h.clock.now());
  h.settle();
  // its bottom row from the left, as it is seen
  const bottom = popup.open.rows()[0].filter((i: number) => i >= 0).map((i: number) => labels[i]).join(' ');
  return [labels.join(' '), on, bottom];
}

function keyOf(h: KeyboardHarness, shortcut: string): string {
  return present(h.scene().keys.find((k: KeyNode) => k.shortcut === shortcut), shortcut).id;
}

function corner(h: KeyboardHarness, id: string): string {
  const key = h.key(id);
  return h.acts.firstShown(key, present(h.acts.firstOf(key), id));
}

// the sum the bar shows: its result, and as written
function sum(): string {
  // decided as the bar is drawn, which the harness does not
  BAR_FOLD.open(false);
  return BAR_FOLD.sumLength() === 0 ? '' : `${BAR_FOLD.sumShown()} ${BAR_FOLD.sumWritten()}`;
}

// text put in as another app would, its last character by the keyboard's own key
function sumAfter(h: KeyboardHarness, text: string): string {
  const field = filled(text + ' ');
  h.switchField(field);
  taps(h, ['backspace']);
  return field.text === text ? sum() : `not ${text}: ${field.text}`;
}

function menuOf(word: string): MenuLine[] {
  return Typing.menu(Typing.shown.candidates.indexOf(word), word, false);
}

function choose(h: KeyboardHarness, word: string, label: string): void {
  let line = present(menuOf(word).find((l: MenuLine) => l.label === label), label);
  Typing.menuAct(line.id);
  // an asking one: its own yes among the lines that take its place
  const sure = line.then.find((l: MenuLine) => l.label.includes('确定'));
  if (sure !== undefined) {
    Typing.menuAct(sure.id);
  }
  h.settle();
}

function lists(favorites: boolean): string {
  CLIPBOARD.show(favorites);
  return CLIPBOARD.list.map((c: ClipCard) => c.shown).join(' ');
}

function clipId(text: string): number {
  return present(CLIPBOARD.list.find((c: ClipCard) => c.shown === text), text).id;
}

// what people do every day, asked of the platform's own keys, popups, panels and bar
export default function dailyHarnessTest() {
  describe('DailyHarness', () => {
    // @Uat("KB-04", "KB-05", "KB-06")
    it('aHeldLetterTypesWhatTheFingerIsLiftedOn', 0, async () =>
      harnessCase('DailyHarness/aHeldLetterTypesWhatTheFingerIsLiftedOn', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field);
        const corners = `${corner(h, 'm')}${corner(h, 'v')}`;
        h.hold('e', HELD_MS);
        const own = field.text;
        empty(h, field);
        const q = held(h, 'q', 0, 0, 'Q');
        const picked = field.text;
        taps(h, ['lang']);
        const english = `${corner(h, 'm')}${corner(h, 'v')}`;
        h.close();
        expect(corners).assertEqual('、？');
        expect(own).assertEqual('3');
        expect(q[0].split(' ').includes('1') && q[0].split(' ').includes('Q')).assertTrue();
        expect(picked).assertEqual('Q');
        expect(english).assertEqual('\\?');
      }));
    // @Uat("KB-16")
    it('theCommasMarksInTwoRowsOneAStep', 0, async () => harnessCase('DailyHarness/theCommasMarksInTwoRowsOneAStep', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const comma = keyOf(h, 'fn/comma');
      const step = 25 * h.acts.density;
      const still = held(h, comma, 0, 0);
      const seen = [`${still[1]} ${field.text[0]}`];
      for (const way of [[step, 0], [0, -step]]) {
        empty(h, field);
        const moved = held(h, comma, way[0], way[1]);
        seen.push(`${moved[1] !== still[1]} ${moved[1] === field.text[0]}`);
      }
      empty(h, field);
      held(h, 'l', 0, -h.acts.pxHeight * 2);
      h.close();
      expect(still[0].split(' ').sort().join('')).assertEqual('。？！：；“‘（）～'.split('').sort().join(''));
      expect(seen.join()).assertEqual('。 。,true true,true true');
      expect(field.text.length > 0).assertTrue();
    }));
    // @Uat("KB-20")
    it('aSearchFieldsReturnPutsTheLettersInThenSearches', 0, async () =>
      harnessCase('DailyHarness/aSearchFieldsReturnPutsTheLettersInThenSearches', async () => {
        const field = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_SEARCH);
        const h = await KeyboardHarness.typing(field);
        const asked = (): number => field.calls.filter((c: string) => c === `keyFunction ${inputMethodEngine.ENTER_KEY_TYPE_SEARCH}`).length;
        taps(h, ['a', 'enter']);
        const first = `${field.text} ${asked()}`;
        taps(h, ['enter']);
        const second = `${field.text} ${asked()}`;
        h.close();
        expect(first).assertEqual('a 0');
        expect(second).assertEqual('a 1');
      }));
    // @Uat("KB-23", "KB-54")
    it('aUrlFieldsEndings', 0, async () => harnessCase('DailyHarness/aUrlFieldsEndings', async () => {
      const field = new FakeField(inputMethodEngine.PATTERN_URI);
      const h = await KeyboardHarness.typing(field);
      const list = held(h, 'domain', 0, 0, '.cn');
      const picked = field.text;
      taps(h, ['lang']);
      const half = (text: string, end: string): string => {
        const f = new FakeField(inputMethodEngine.PATTERN_URI);
        h.switchField(f);
        taps(h, text.split('').map((c: string) => c === '.' ? 'dot' : c));
        const offers = ADDRESSES.offers.map((o: AddressOffer) => o.shown).join(' ');
        const offer = ADDRESSES.offers.find((o: AddressOffer) => o.shown === end);
        if (offer !== undefined) {
          Typing.takeAddress(offer);
          h.settle();
        }
        return `${offers} > ${f.text}`;
      };
      const finished = [half('baidu.c', '.com'), half('sina.com.c', '.com.cn'), half('sina.cn.c', '')];
      h.close();
      expect(['.cn', '.net', '.org'].every((e: string) => list[0].split(' ').includes(e))).assertTrue();
      expect(picked).assertEqual('.cn');
      expect(finished.join(', ')).assertEqual('.com .cn .com.cn > baidu.com, .com.cn > sina.com.cn,  > sina.cn.c');
    }));
    // @Uat("KB-46")
    it('lettersAfterTheAtNarrowTheSuffixes', 0, async () => harnessCase('DailyHarness/lettersAfterTheAtNarrowTheSuffixes', async () => {
      // a page's own, as ArkUI's: English
      const field = new FakeField(inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, 'EntryAbility');
      const h = await KeyboardHarness.typing(field);
      h.type('zhang');
      taps(h, ['at', 'g']);
      const offers = ADDRESSES.offers.map((o: AddressOffer) => o.shown).join(' ');
      Typing.takeAddress(ADDRESSES.offers[0]);
      h.settle();
      h.close();
      expect(offers).assertEqual('@gmail.com');
      expect(`${field.text} ${field.start}`).assertEqual('zhang@gmail.com 15');
    }));
    // @Uat("KB-32", "KB-38")
    it('noGlideAndNoHeldSpaceUnlessAsked', 0, async () => harnessCase('DailyHarness/noGlideAndNoHeldSpaceUnlessAsked', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([SPACE_LONG_PRESS, 'None']));
      taps(h, ['lang']);
      const glides = Typing.glides();
      h.slide('h', [[-3.2, -1], [1.8, 0], [2.8, -1]]);
      const slid = `${field.text}${field.preview}`;
      h.switchField(new FakeField());
      const next = new FakeField();
      h.switchField(next);
      taps(h, ['a', 'b']);
      h.hold('space', 1000);
      h.close();
      expect(glides).assertFalse();
      expect(slid.length <= 1).assertTrue();
      expect(next.text).assertEqual('ab ');
    }));
    // @Uat("KB-61")
    it('downIsTheLettersCommandUpItsCorner', 0, async () => harnessCase('DailyHarness/downIsTheLettersCommandUpItsCorner', async () => {
      const field = filled('一些字');
      const h = await KeyboardHarness.typing(field);
      h.swipe('a', 0, 1.5);
      const all = `${field.start} ${field.end}`;
      const plain = new FakeField();
      h.switchField(plain);
      h.swipe('s', 0, 1.5);
      const s = h.preedit() + plain.text;
      const at = new FakeField();
      h.switchField(at);
      h.swipe('a', 0, -1.5);
      const secret = new FakeField(inputMethodEngine.PATTERN_PASSWORD);
      h.switchField(secret);
      const calls = secret.calls.length;
      h.swipe('c', 0, 1.5);
      const quiet = secret.calls.length === calls && secret.text === '';
      h.close();
      expect(all).assertEqual('0 3');
      expect(s).assertEqual('s');
      expect(at.text).assertEqual('@');
      expect(quiet).assertTrue();
    }));
    // @Uat("KB-112")
    it('aHeldBackspaceStopsWhereTheCodeEnds', 0, async () => harnessCase('DailyHarness/aHeldBackspaceStopsWhereTheCodeEnds', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.type('nihao');
      taps(h, ['space']);
      h.type('nihao');
      h.hold('backspace', 4000);
      const first = `${field.text}|${h.preedit()}`;
      h.hold('backspace', 2000);
      const second = field.text;
      h.close();
      expect(first).assertEqual('你好|');
      expect(second).assertEqual('');
    }));
    // @Uat("PAN-14")
    it('theNumberPadsSpaceMovesTheCursor', 0, async () => harnessCase('DailyHarness/theNumberPadsSpaceMovesTheCursor', async () => {
      const field = filled('今天天气很好');
      const h = await KeyboardHarness.typing(field);
      taps(h, ['numbers']);
      const b = h.key('space').hit.bounds;
      drag(h, 'space', -(b.right - b.left) * 0.8, 0, 400);
      taps(h, ['1']);
      h.close();
      expect(field.text.replace('1', '')).assertEqual('今天天气很好');
      expect(field.text.indexOf('1') < 6 && field.text.includes('1')).assertTrue();
    }));
    // @Uat("PAN-03", "PAN-08")
    it('thePadsSymbolsKeyOpensTheSymbolsAndBack', 0, async () =>
      harnessCase('DailyHarness/thePadsSymbolsKeyOpensTheSymbolsAndBack', async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const seen: string[] = [];
        for (const keys of [['numbers', 'symbols'], ['numbers'], ['back', 'symbols', 'back']]) {
          taps(h, keys);
          seen.push(h.acts.shownBoard());
        }
        h.close();
        expect(seen.join()).assertEqual('Symbol,Number,Text');
      }));
    // @Uat("PY-33", "PY-68")
    it('aCandidatesMenuAndWhatItDidUndone', 0, async () => harnessCase('DailyHarness/aCandidatesMenuAndWhatItDidUndone', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      h.type('shi');
      const word = present(Typing.shown.candidates.slice(0, 8).find((c: string) => c.length === 1 && c !== '是'), 'another character');
      const before = menuOf(word).map((l: MenuLine) => l.label);
      Typing.pick(Typing.shown.candidates.indexOf(word), word);
      h.settle();
      h.type('shi');
      const after = menuOf(word).map((l: MenuLine) => l.label);
      choose(h, '是', '屏蔽');
      const said = Typing.shown.said;
      const blocked = Typing.shown.candidates.includes('是');
      Typing.undoAct();
      h.settle();
      taps(h, ['backspace', 'backspace', 'backspace']);
      h.type('shi');
      const undone = Typing.shown.candidates.includes('是');
      choose(h, '是', '屏蔽');
      const again = Typing.shown.said;
      taps(h, ['a']);
      const typed = Typing.shown.said;
      h.close();
      expect(['屏蔽', '固定首位', '往后排', '为什么排在这'].every((l: string) => before.includes(l))).assertTrue();
      expect(before.some((l: string) => ['忘掉学到的', '删除', '取消固定'].includes(l))).assertFalse();
      expect(after.includes('忘掉学到的')).assertTrue();
      expect(said).assertEqual('已屏蔽「是」');
      expect(blocked).assertFalse();
      expect(undone).assertTrue();
      expect(`${again}|${typed}`).assertEqual('已屏蔽「是」|');
    }));
    // @Uat("PY-87", "PY-88", "PY-89")
    it('theFourteenKeysSeparatorCornersAndPopups', 0, async () =>
      harnessCase('DailyHarness/theFourteenKeysSeparatorCornersAndPopups', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'Keys14']));
        taps(h, ['apostrophe']);
        const idle = field.text;
        empty(h, field);
        taps(h, ['r3c1', 'r1c4', 'apostrophe', 'r2c1', 'r3c3']);
        const code = h.preedit().replace(/[| ']/g, '');
        const first = Typing.shown.candidates[0];
        taps(h, ['space']);
        const split = field.text;
        empty(h, field);
        up(h, 'r1c1');
        up(h, 'r3c3');
        const corners = field.text;
        empty(h, field);
        taps(h, ['r3c3', 'r1c4']);
        const best = Typing.shown.candidates[0];
        up(h, 'r1c2');
        const swiped = field.text === `${best}2`;
        empty(h, field);
        taps(h, ['r3c3', 'r1c4']);
        const you = Typing.shown.candidates[0];
        const list = held(h, 'r1c1', 0, 0, 'q');
        const letter = field.text === `${you}q`;
        empty(h, field);
        const as = held(h, 'r2c1', 0, 0)[0].split(' ');
        h.close();
        expect(idle).assertEqual('‘’');
        expect(code).assertEqual('xian');
        expect(`${first} ${split}`).assertEqual('西安 西安');
        expect(corners).assertEqual('1@');
        expect(swiped).assertTrue();
        expect(list[2]).assertEqual('1 Q W q w');
        expect(letter).assertTrue();
        expect(['6', 'A', 'S', 'a', 's', '@', '*'].every((c: string) => as.includes(c))).assertTrue();
      }));
    // @Uat("PY-105")
    it('pinyinOnEighteenKeys', 0, async () => harnessCase('DailyHarness/pinyinOnEighteenKeys', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(['pinyin_keyboard', 'Keys18']));
      const letters = h.scene().keys.filter((k: KeyNode) => /^r\dc\d$/.test(k.id)).map((k: KeyNode) => k.label).join(' ');
      const l = held(h, 'r2c6', 0, 0)[0];
      empty(h, field);
      taps(h, ['r3c4', 'r1c6', 'r2c4', 'r2c1', 'r1c6']);
      const at = Typing.shown.candidates.indexOf('你好');
      Typing.pick(at, '你好');
      h.settle();
      h.close();
      expect(letters).assertEqual('Q WE RT Y U IO P A SD FG H JK L Z XC V BN M');
      // the ; stays in the list, a scheme's : alone goes (KB-84)
      expect(/[:：]/.test(l)).assertFalse();
      expect(at >= 0 && at < 8).assertTrue();
      expect(field.text).assertEqual('你好');
    }));
    // @Uat("T9-09", "T9-10", "T9-22", "T9-23", "T9-24", "T9-27")
    it('theNineKeysHeldAndSwiped', 0, async () => harnessCase('DailyHarness/theNineKeysHeldAndSwiped', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(NINE_PINYIN));
      const note: string[] = [];
      const five = held(h, '5', 0, 0, 'L')[2];
      note.push(`${field.text}|${h.preedit()}`);
      empty(h, field);
      taps(h, ['6', '4']);
      const you = Typing.shown.candidates.slice(0, 2);
      held(h, '5', 0, 0, 'l');
      note.push(`${field.text === `${you[0]}l`}|${h.preedit()}`);
      empty(h, field);
      up(h, '8');
      note.push(`${field.text}|${h.preedit()}`);
      empty(h, field);
      taps(h, ['6', '4']);
      up(h, '2');
      note.push(`${field.text === `${you[0]}2`}|${h.preedit()}`);
      empty(h, field);
      taps(h, ['6', '4']);
      let then = Typing.shown.candidates[0];
      held(h, '2', 0, 0, '2');
      note.push(`${field.text === `${then}2`}|${h.preedit()}`);
      empty(h, field);
      taps(h, ['9', '4']);
      const nine = Typing.shown.candidates[0];
      up(h, '1');
      note.push(`${field.text === `${nine}1`}|${h.preedit()}`);
      empty(h, field);
      taps(h, ['4', '4'], 20);
      note.push(`${h.preedit().replace(/[| ']/g, '').length} ${Typing.candidatesFrom(0, 30).words.some((w: string) => ['哈哈', '广告', '个个'].includes(w))}`);
      taps(h, ['backspace', 'backspace', '1', '1'], 20);
      note.push(field.text);
      empty(h, field);
      const below = held(h, '2', 0, h.acts.pxHeight)[0].split(' ');
      note.push(`${field.text}|${h.preedit()}`);
      taps(h, ['6', '4']);
      then = Typing.shown.candidates[0];
      held(h, '2', 0, 0, '！');
      note.push(`${field.text === `${then}！`}|${h.preedit()}`);
      h.close();
      expect(five).assertEqual('l j K 5 J L k');
      expect(['c', 'a', 'B', '2', 'A', 'C', 'b', '@', '！', '“'].every((c: string) => below.includes(c))).assertTrue();
      expect(note.join(', ')).assertEqual('L|, true|, 8|, true|, true|, true|, 2 true, ：：, |, true|');
    }));
    // @Uat("T9-31", "T9-32")
    it('englishsNineKeysShiftAndOne', 0, async () => harnessCase('DailyHarness/englishsNineKeysShiftAndOne', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(NINE_PINYIN, NINE_ENGLISH, ['english_auto_caps', true],
        [ENABLED_METHODS, JSON.stringify([ENGLISH])]));
      const face = (): string => `${h.acts.shift} ${h.key('4').label}`;
      const seen = [face()];
      taps(h, ['4', '3', '5', '5', '6', 'space']);
      seen.push(field.text, face());
      taps(h, ['shift', '4', '6', 'space']);
      const one = field.text.substring(6);
      // else this ⇧ and the last one are the two taps
      h.clock.advance(1000);
      taps(h, ['shift', 'shift', '4', '6', 'space']);
      const two = field.text.substring(6 + one.length).trim();
      const next = new FakeField();
      h.switchField(next);
      h.acts.setShift('none');
      taps(h, ['3', '6', '6', '1', '8', 'space']);
      const dont = next.text;
      empty(h, next);
      taps(h, ['1', '1'], 20);
      h.clock.advance(1500);
      h.settle();
      h.close();
      expect(seen.join()).assertEqual('once GHI,Hello ,none ghi');
      expect(`${/^[A-Z]['a-z]+ $/.test(one)} ${/^[A-Z']+$/.test(two)}`).assertEqual('true true');
      expect(dont.toLowerCase()).assertEqual('don\'t ');
      expect(next.text).assertEqual(';');
    }));
    // @Uat("T9-33", "T9-86")
    it('englishsNineKeysMultiTapAndTheHeldU', 0, async () => harnessCase('DailyHarness/englishsNineKeysMultiTapAndTheHeldU', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(NINE_PINYIN, NINE_ENGLISH, ['t9_english_typing', 'MultiTap']));
      held(h, '8', 0, 0, 'u');
      const pinyin = `${field.text}|${h.preedit()}`;
      taps(h, ['lang']);
      empty(h, field);
      held(h, '8', 0, 0, 'U');
      const upper = `${field.text}|${h.preedit()}`;
      empty(h, field);
      for (const run of [['4', '4'], ['3', '3'], ['5', '5', '5'], ['5', '5', '5'], ['6', '6', '6']]) {
        taps(h, run, 20);
        h.clock.advance(1500);
        h.settle();
      }
      const none = Typing.shown.candidates.length;
      h.close();
      expect(pinyin).assertEqual('u|');
      expect(upper).assertEqual('U|');
      expect(`${field.text} ${none}`).assertEqual('hello 0');
    }));
    // @Uat("T9-112")
    it('theNineKeysColumnFixesALetterAtATime', 0, async () => harnessCase('DailyHarness/theNineKeysColumnFixesALetterAtATime', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(NINE_PINYIN));
      taps(h, ['2', '2', '3']);
      const column = (): string => Typing.shown.syllables.slice(-3).join('');
      const seen = [column()];
      for (const letter of ['A', 'B', 'D']) {
        Typing.key(syllableKey(Typing.shown.syllables.indexOf(letter), Typing.shown.syllablesId) ?? '');
        h.settle();
        seen.push(column());
      }
      const first = Typing.shown.candidates[0];
      taps(h, ['space']);
      h.close();
      expect(seen.join()).assertEqual('ABC,ABC,DEF,');
      expect(`${first} ${field.text}`).assertEqual('abd abd');
    }));
    // no key of ; in halves: L's list spells ing with it, a mark with nothing typed; a list of the user's types it
    // @Uat("LS-29")
    it('inHalvesLsListSpellsIng', 0, async () => harnessCase('DailyHarness/inHalvesLsListSpellsIng', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
        [storedAs(SHUANGPIN_SCHEME), 'MS']));
      const said: string[] = [];
      const styles = (to: string): void => [false, true].forEach((landscape: boolean) => Typing.putStyle(styleKey(landscape), to));
      try {
        styles('SPLIT');
        h.acts.rebuild();
        const key = h.scene().keys.some((k: KeyNode) => k.id === 'semicolon');
        const pick = (): void => {
          const items = held(h, 'l', 0, 0);
          empty(h, field);
          said.push(items.join(' ').includes(';') ? ';' : '；');
        };
        pick();
        const label = said.pop()!;
        taps(h, ['x']);
        held(h, 'l', 0, 0, label);
        const xing = Typing.candidatesFrom(0, 40).words.includes('性');
        said.push(`${key} ${xing} ${field.text}`);
        taps(h, ['backspace', 'backspace']);
        empty(h, field);
        held(h, 'l', 0, 0, label);
        said.push(field.text);
        empty(h, field);
        await h.put(KEY_LISTS, '@2\nfull/l\tset\t*\tl\t;');
        h.switchField(field);
        taps(h, ['x']);
        const own = held(h, 'l', 0, 0, label);
        said.push(field.text.endsWith('；') ? 'typed' : `${own.join(' ')}: ${field.text}`);
      } finally {
        await h.put(KEY_LISTS, '');
        styles('NORMAL');
        h.close();
      }
      expect(said.join('|')).assertEqual('false true |；|typed');
    }));
    // @Uat("SP-03", "SP-16")
    it('microsoftsSemicolonIsAFinal', 0, async () => harnessCase('DailyHarness/microsoftsSemicolonIsAFinal', async () => {
      const own: [string, preferences.ValueType][] = [[ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
        [storedAs(SHUANGPIN_SCHEME), 'MS']];
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings(...own));
      const l = h.key('l').bounds;
      const key = present(h.scene().keys.find((k: KeyNode) => k.bounds.left > l.left && Math.abs(k.bounds.top - l.top) < 2),
        'the key right of l').id;
      taps(h, ['x', key]);
      const xing = ['性', '星'].every((c: string) => Typing.candidatesFrom(0, 40).words.includes(c));
      const none = field.text;
      taps(h, ['backspace', 'backspace', key]);
      const mark = field.text;
      empty(h, field);
      taps(h, ['n', 'i']);
      const you = Typing.shown.candidates[0];
      taps(h, [key]);
      const after = field.text === `${you}；`;
      h.close();
      const eighteen = await KeyboardHarness.typing(new FakeField(), settings(...own, [SHUANGPIN_KEYBOARD, 'Keys18']));
      const face = eighteen.key('r2c6').label ?? '';
      taps(eighteen, ['r3c5', 'r2c6']);
      const ming = Typing.shown.candidates.slice(0, 8).some((c: string) => c === '明' || c === '名');
      taps(eighteen, ['backspace', 'backspace', 'r2c6', 'r1c2']);
      const le = Typing.shown.candidates.slice(0, 8).includes('了');
      eighteen.close();
      expect(xing).assertTrue();
      expect(`${none}|${mark}`).assertEqual('|；');
      expect(after).assertTrue();
      expect(/^L[;；]$/.test(face)).assertTrue();
      expect(ming && le).assertTrue();
    }));
    // @Uat("SP-26")
    it('microsoftLeavesTheFourteenKeysForEighteen', 0, async () =>
      harnessCase('DailyHarness/microsoftLeavesTheFourteenKeysForEighteen', async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
          [SHUANGPIN_KEYBOARD, 'Keys14'], [storedAs(SHUANGPIN_SCHEME), 'Ziranma']));
        const letters = (): string => h.scene().keys.filter((k: KeyNode) => /^r\dc\d$/.test(k.id)).map((k: KeyNode) => k.label).join(' ');
        const fourteen = letters();
        taps(h, ['r3c3', 'r1c4', 'r2c3', 'r2c4']);
        const hello = Typing.shown.candidates.slice(0, 8).includes('你好');
        await h.put(storedAs(SHUANGPIN_SCHEME), 'MS');
        h.switchField(new FakeField());
        const microsoft = letters();
        h.close();
        expect(fourteen).assertEqual('QW ER TY UI OP AS DF GH JK L ZX CV BN M');
        expect(hello).assertTrue();
        expect(/^Q WE RT Y U IO P A SD FG H JK L[;；] Z XC V BN M$/.test(microsoft)).assertTrue();
      }));
    // @Uat("SP-28")
    it('noSemicolonWhereTheSchemeHasNone', 0, async () => harnessCase('DailyHarness/noSemicolonWhereTheSchemeHasNone', async () => {
      const seen: string[] = [];
      for (const scheme of ['Xiaohe', 'Ziranma']) {
        for (const board of [['Keys18', 'r2c6'], ['NineKeys', '5']]) {
          const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([SHUANGPIN, ENGLISH])],
            [SHUANGPIN_KEYBOARD, board[0]], [storedAs(SHUANGPIN_SCHEME), scheme]));
          const face = (h.key(board[1]).label ?? '').toUpperCase();
          seen.push(`${face} ${/[:：]/.test(held(h, board[1], 0, 0)[0])}`);
          h.close();
        }
      }
      expect(seen.join()).assertEqual('L false,JKL false,L false,JKL false');
    }));
    // @Uat("TB-16", "TB-17")
    it('theMarksAndTheWidthTurnedOver', 0, async () => harnessCase('DailyHarness/theMarksAndTheWidthTurnedOver', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      Typing.flipToggle('punctuation');
      h.settle();
      taps(h, [keyOf(h, 'fn/comma')]);
      Typing.flipToggle('punctuation');
      Typing.flipToggle('full_width');
      h.settle();
      h.swipe('q', 0, -1.5);
      const chinese = field.text;
      taps(h, ['lang']);
      empty(h, field);
      h.swipe('q', 0, -1.5);
      const english = field.text;
      h.close();
      expect(chinese).assertEqual(',１');
      expect(english).assertEqual('1');
    }));
    // @Uat("TB-26", "TB-97", "TB-98")
    it('aSumsResultInItsPlaceNotADates', 0, async () => harnessCase('DailyHarness/aSumsResultInItsPlaceNotADates', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const taken: string[] = [];
      for (const keys of ['1+2*2=', '1+2*2']) {
        const f = filled(`${keys} `);
        h.switchField(f);
        taps(h, ['backspace']);
        const shown = sum();
        Typing.takeSum(true);
        h.settle();
        taken.push(`${shown.split(' ')[0]} ${f.text} ${sum()}`);
      }
      const quiet = ['2024-12-18', '12/18', '3-5', '1.5-2', '12.18-12.25', '50%-60%', '3·15', '138-0013-8000', '007+1', '10:30+5',
        '1920x1080', '1920*1080'].filter((t: string) => sumAfter(h, t) !== '');
      const asked = `${sumAfter(h, '12.18-12.25=')}, ${sumAfter(h, '2024-12-18=')}`;
      const after = sumAfter(h, '好的，3+3');
      const good = present(h.field, 'field');
      Typing.takeSum(false);
      h.settle();
      h.close();
      expect(taken.join()).assertEqual('5 5 ,5 5 ');
      expect(quiet.join()).assertEqual('');
      expect(asked).assertEqual('-0.07 12.18-12.25=-0.07, 1994 2024-12-18=1994');
      expect(after).assertEqual('6 3+3=6');
      expect(good.text).assertEqual('好的，3+3=6');
    }));
    // @Uat("TB-33", "TB-71", "TB-72")
    it('recentAndFavouritesApart', 0, async () => harnessCase('DailyHarness/recentAndFavouritesApart', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const now = Date.now();
      const add = (text: string, ago: number): void => {
        present(Typing.clips(), 'the clipboard').add(text, now - ago, 50);
      };
      add('公园', 5000);
      add('散步', 4000);
      Typing.openClipboard();
      CLIPBOARD.open();
      h.settle();
      lists(false);
      CLIPBOARD.act('Favorite', { id: clipId('公园'), actions: [] });
      CLIPBOARD.remove(null);
      const cleared = `${Typing.shown.said}|${lists(false)}|${lists(true)}`;
      Typing.undoAct();
      const back = lists(false);
      CLIPBOARD.act('Delete', { id: clipId('公园'), actions: [] });
      const deleted = `${lists(false)}|${lists(true)}`;
      add('公园', 3000);
      const again = `${lists(false)}|${lists(true)}`;
      CLIPBOARD.act('Unfavorite', { id: clipId('公园'), actions: [] });
      const kept = `${Typing.shown.said}|${lists(false)}|${lists(true)}`;
      Typing.undoAct();
      const restored = lists(true);
      lists(false);
      CLIPBOARD.act('Delete', { id: clipId('公园'), actions: [] });
      lists(true);
      CLIPBOARD.act('Unfavorite', { id: clipId('公园'), actions: [] });
      const moved = `${Typing.shown.said}|${lists(false)}|${lists(true)}`;
      Typing.undoAct();
      const last = `${lists(false)}|${lists(true)}`;
      CLIPBOARD.close();
      Typing.shown.clipboard = false;
      h.close();
      expect(cleared).assertEqual('已删除 2 项||公园');
      expect(back).assertEqual('散步 公园');
      expect(deleted).assertEqual('散步|公园');
      expect(again).assertEqual('公园 散步|公园');
      expect(kept).assertEqual('已取消收藏|公园 散步|');
      expect(restored).assertEqual('公园');
      expect(moved).assertEqual('已取消收藏，放回「最近」|公园 散步|');
      expect(last).assertEqual('散步|公园');
    }));
    // @Uat("PY-29")
    it('blockingAWordSaysWhereAndAsksFirst', 0, async () => harnessCase('DailyHarness/blockingAWordSaysWhereAndAsksFirst', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      h.type('shi');
      const block = present(menuOf('是').find((l: MenuLine) => l.label === '屏蔽'), '屏蔽');
      const asked = block.then.map((l: MenuLine) => l.label).join('');
      Typing.menuAct(block.id);
      h.settle();
      const unsure = Typing.shown.candidates.includes('是');
      Typing.menuAct(present(block.then.find((l: MenuLine) => l.label.includes('确定')), '确定').id);
      h.settle();
      taps(h, ['backspace', 'backspace', 'backspace']);
      h.type('shi');
      const left = Typing.candidatesFrom(0, 30).words;
      h.close();
      expect(['打字', '手写', '语音', '联想'].filter((w: string) => !asked.includes(w)).join()).assertEqual('');
      expect(unsure).assertTrue();
      expect(left.length > 0 && !left.includes('是')).assertTrue();
    }));
    // a password's letters go in as they are here, with no word to pick: nothing of them is in the words after
    // @Uat("PR-108")
    it('chineseTypedInAPasswordIsNotLearned', 0, async () => harnessCase('DailyHarness/chineseTypedInAPasswordIsNotLearned', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      h.type('wangxiaoming');
      const first = Typing.shown.candidates[0];
      const typed: string[] = [];
      for (let i = 0; i < 2; i++) {
        const secret = new FakeField(inputMethodEngine.PATTERN_PASSWORD);
        h.switchField(secret);
        if (Typing.shown.im === ENGLISH) {
          taps(h, ['lang']);
        }
        h.type('wangxiaoming');
        typed.push(`${secret.text} ${Typing.shown.candidates.length}`);
      }
      h.switchField(new FakeField());
      if (Typing.shown.im === ENGLISH) {
        taps(h, ['lang']);
      }
      h.type('wangxiaoming');
      const after = Typing.shown.candidates[0];
      const words = Typing.candidatesFrom(0, 60).words.includes('汪小明');
      h.close();
      expect(typed.join()).assertEqual('wangxiaoming 0,wangxiaoming 0');
      expect(`${first} ${after} ${words}`).assertEqual('王小明 王小明 false');
    }));
    // @Uat("TBL-22")
    it('wubiAndPinyinTogether', 0, async () => harnessCase('DailyHarness/wubiAndPinyinTogether', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field, settings([ENABLED_METHODS, JSON.stringify([WUBI_PINYIN, ENGLISH])]));
      h.type('wqiy');
      const you = `${field.text}|${Typing.shown.candidates[0]}`;
      const shift = h.scene().keys.some((k: KeyNode) => k.id === 'shift') && !h.scene().keys.some((k: KeyNode) => k.label === '拼');
      taps(h, ['backspace', 'backspace', 'backspace', 'backspace']);
      h.type('hao');
      const words = Typing.candidatesFrom(0, 30).words;
      h.close();
      expect(you).assertEqual('|你');
      expect(shift).assertTrue();
      expect(['好', '号', '虚'].filter((w: string) => !words.includes(w)).join()).assertEqual('');
    }));
    // a private field is not told apart here (platforms.md): a password's and a terminal's, and the way out of it
    // @Uat("TBL-100", "TM-04")
    it('aTableWordTypedApartInAPasswordIsNotLearned', 0, async () =>
      harnessCase('DailyHarness/aTableWordTypedApartInAPasswordIsNotLearned', async () => {
        const h = await KeyboardHarness.typing(new FakeField(), settings([ENABLED_METHODS, JSON.stringify([WUBI, ENGLISH])]));
        const apart = (field: FakeField, mark: boolean): string => {
          h.switchField(field);
          if (Typing.shown.im === ENGLISH) {
            taps(h, ['lang']);
          }
          for (const c of [['sb', '李'], ['je', '明']]) {
            h.type(c[0]);
            const at = Typing.candidatesFrom(0, 30).words.indexOf(c[1]);
            // none in a password, whose letters go in as they are
            if (at >= 0) {
              Typing.pick(at, c[1]);
              h.settle();
            }
          }
          if (mark) {
            taps(h, ['comma']);
          }
          h.switchField(new FakeField());
          if (Typing.shown.im === ENGLISH) {
            taps(h, ['lang']);
          }
          h.type('sbj');
          const listed = Typing.candidatesFrom(0, 30).words.includes('李明');
          taps(h, ['backspace', 'backspace', 'backspace']);
          return `${field.text} ${listed}`;
        };
        const seen = [apart(new FakeField(inputMethodEngine.PATTERN_PASSWORD), true),
          apart(new FakeField(inputMethodEngine.PATTERN_PASSWORD), false),
          apart(new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_NEWLINE, '', 'je.jia.termony'), false),
          apart(new FakeField(), false)];
        h.close();
        expect(seen.join()).assertEqual('sbje, false,sbje false,李明 false,李明 true');
      }));
  });
}
