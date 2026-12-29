import { describe, expect, it } from '@ohos/hypium';
import { journalClear, journalRead, sumRead, TouchAct } from 'libyoumo_ohos.so';
import { preferences } from '@kit.ArkData';
import { inputMethodEngine } from '@kit.IMEKit';
import { ImeEvents } from '../../../main/ets/ime/ImeEvents';
import { EDIT_TELLS, IME_AWAY } from './ClientCases';
import { FakeField } from './FakeField';
import { Ink } from '../../../main/ets/ime/Ink';
import { KeyboardHarness } from './KeyboardHarness';
import { harnessCase } from './Strict';
import { TOOLBAR } from '../../../main/ets/ime/Toolbar';
import { Typing } from '../../../main/ets/ime/Typing';
import { FIELD_INFO } from '../../../main/ets/common/FieldInfo';
import { putInspector } from '../../../main/ets/common/Journal';
import { FIELD_INSPECTOR } from '../../../main/ets/common/Settings';
import { storedAs, WUBI_VERSION } from '../../../main/ets/common/InputMethods';

// [key] after a code typed in [field]: the field's text, with + where the code goes on by it
function keyAfterACode(h: KeyboardHarness, field: FakeField, key: string): string {
  const before = h.preedit().length;
  Typing.key(key);
  h.settle();
  return `${field.text}${h.preedit().length > before ? '+' : ''}`;
}

export default function fieldHarnessTest() {
  describe('FieldHarness', () => {
    // the calls and what is told back as measured on the emulator: 你好 inserted, the cursor told at 2; ⌫ deletes
    // forward (toward the start), the cursor told at 1
    it('clientSmoke', 0, async () => harnessCase('FieldHarness/clientSmoke', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      field.calls.splice(0, field.calls.length);
      h.type('nihao');
      h.tap('space');
      const inserted = field.calls.filter((c: string) => !c.startsWith('preview') && c !== 'finishPreview').join();
      const told = field.told.length;
      h.settle();
      h.tap('backspace');
      const deleted = field.calls.slice(-1).join();
      const toldDelete = field.told.map((at: number[]) => at.join(' ')).join();
      h.settle();
      const text = field.text;
      h.close();
      expect(inserted).assertEqual('insert 你好');
      expect(told).assertEqual(EDIT_TELLS);
      expect(deleted).assertEqual('deleteForward 1');
      expect(toldDelete).assertEqual('1 1');
      expect(text).assertEqual('你');
    }));
    // @Uat("LC-54")
    it('aKeyHeldGoesOnInItsFieldStartedAgainAndInNoOther', 0, async () => harnessCase('FieldHarness/aKeyHeldGoesOnInItsFieldStartedAgainAndInNoOther',
      async () => {
        const h = await KeyboardHarness.typing(new FakeField());
        const typed = (pattern: number = inputMethodEngine.PATTERN_TEXT, text: string = '甲乙丙丁', windowId: number = 1): FakeField => {
          const f = new FakeField(pattern, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, '', '', false, '', windowId);
          f.text = text;
          f.start = f.end = text.length;
          return f;
        };
        // ⌫ held in [first] till [next] starts, then 500 ms more: characters gone before and after
        const held = (first: FakeField, next: (f: FakeField) => FakeField, types: boolean = true): string => {
          h.switchField(first);
          if (types) {
            Typing.text('一二三四五六七八');
          }
          h.settle();
          const f = h.press('backspace');
          h.clock.advance(600);
          h.settle();
          const before = (types ? 12 : 4) - first.text.length;
          const other = next(first);
          const from = other.text.length;
          h.switchField(other);
          h.clock.advance(200);
          h.settle();
          const after = from - other.text.length;
          h.lift(f, 'backspace');
          return `${before > 0} ${after > 0}`;
        };
        const alike = (f: FakeField, windowId: number = 1): FakeField => typed(inputMethodEngine.PATTERN_TEXT, f.text, windowId);
        const password = inputMethodEngine.PATTERN_PASSWORD;
        const rows = [
          held(typed(), (f: FakeField) => f),
          held(typed(), (f: FakeField) => alike(f)),
          // as long, other words: another box of the same form
          held(typed(), (f: FakeField) => typed(inputMethodEngine.PATTERN_TEXT, '子'.repeat(f.text.length))),
          held(typed(), () => typed()),
          // nothing written in it: told by what ⌫ read
          held(typed(), (f: FakeField) => typed(inputMethodEngine.PATTERN_TEXT, '子'.repeat(f.text.length)), false),
          held(typed(), (f: FakeField) => alike(f, 2)),
          held(typed(), (f: FakeField) => typed(password, f.text)),
          held(typed(password), (f: FakeField) => f)
        ];
        h.close();
        expect(rows.join()).assertEqual('true true,true true,true false,true false,true false,true false,true false,true false');
      }));
    // @Uat("LC-54")
    it('aLetterHeldIsTypedOnceItsFieldStartedAgain', 0, async () => harnessCase('FieldHarness/aLetterHeldIsTypedOnceItsFieldStartedAgain', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const held = (next: () => FakeField): string => {
        h.switchField(field);
        Typing.text('甲');
        h.settle();
        const f = h.press('q');
        h.switchField(next());
        h.lift(f, 'q');
        const typed = h.preedit();
        Typing.key('backspace');
        h.settle();
        return typed;
      };
      const same = held(() => field);
      const other = held(() => new FakeField());
      h.close();
      expect(same).assertEqual('q');
      expect(other).assertEqual('');
    }));
    // @Uat("LC-54")
    it('whatIsHalfWrittenStaysInItsFieldStartedAgain', 0, async () => harnessCase('FieldHarness/whatIsHalfWrittenStaysInItsFieldStartedAgain',
      async () => {
        const field = new FakeField();
        const h = await KeyboardHarness.typing(field, new Map([['handwriting_pause', 'Slowest']]));
        Typing.text('甲');
        h.settle();
        if (!Typing.shown.handwriting) {
          Typing.flipHandwriting();
        }
        const ink = Typing.ink as Ink;
        ink.down(80, 150);
        ink.moved([140, 150, 200, 150, 260, 150, 320, 150]);
        ink.up();
        await h.until(() => Typing.composing(), 10000);
        const read = h.preedit();
        h.switchField(field);
        const again = `${ink.written()} ${h.preedit() === read} ${Typing.shown.said}|${field.text}`;
        h.tap('space');
        h.settle();
        const text = field.text;
        // nothing written before the ink: another box as long, other words
        const box = (text: string): FakeField => {
          const f = new FakeField();
          f.text = text;
          f.start = f.end = text.length;
          return f;
        };
        const inks: boolean[] = [];
        for (const words of ['甲乙', '丙丁']) {
          h.switchField(box('甲乙'));
          ink.down(80, 150);
          ink.moved([140, 150, 200, 150, 260, 150, 320, 150]);
          ink.up();
          h.switchField(box(words));
          inks.push(ink.written());
        }
        h.switchField(field);
        // written once more, and gone in a password's
        ink.down(80, 150);
        ink.moved([140, 150, 200, 150, 260, 150, 320, 150]);
        ink.up();
        const next = new FakeField(inputMethodEngine.PATTERN_PASSWORD);
        next.text = field.text;
        next.start = next.end = next.text.length;
        h.switchField(next);
        const password = `${ink.written()} ${Typing.composing()} ${Typing.shown.said}|${next.text === field.text}`;
        h.close();
        expect(again).assertEqual('true true |甲');
        expect(text).assertEqual('甲一');
        expect(inks.join()).assertEqual('true,false');
        expect(password).assertEqual('false false |true');
      }));
    // the log can be sent to us: a field is there by its numbers, never what is typed in it or what it says of itself
    // @Uat("ST-29")
    it('theLogHasTheFieldAndNothingTyped', 0, async () => harnessCase('FieldHarness/theLogHasTheFieldAndNothingTyped', async () => {
      const field = new FakeField();
      const h = await KeyboardHarness.typing(field);
      const root = Typing.voiceRoot() ?? '';
      journalClear(root);
      const next = new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_SEARCH);
      // twice within a moment, as the system starts a field
      h.switchField(next);
      h.switchField(next);
      h.type('nihao');
      h.tap('space');
      h.settle();
      const log = journalRead(root);
      const text = next.text;
      h.close();
      expect(text).assertEqual('你好');
      expect(log.split('field: pattern=').length).assertEqual(2);
      expect(/你好|nihao|bundle/.test(log)).assertFalse();
    }));
    // @Uat("ST-591")
    it('theInspectorKeepsAFieldOnlyWhileOnAndNeverAPassword', 0, async () => harnessCase('FieldHarness/theInspectorKeepsAFieldOnlyWhileOnAndNeverAPassword', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const kept = (): boolean => h.store().dataFiles.list().includes(FIELD_INFO);
      await putInspector(h.store(), true);
      h.switchField(new FakeField(inputMethodEngine.PATTERN_PASSWORD));
      const password = kept();
      h.switchField(new FakeField(inputMethodEngine.PATTERN_URI));
      const on = kept();
      await putInspector(h.store(), false);
      const off = kept();
      // told of the field before it reads the settings anew
      h.switchField(new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_SEARCH));
      const next = kept();
      h.close();
      expect([password, on, off, next].join()).assertEqual('false,true,false,false');
    }));
    // @Uat("ST-591")
    it('aFieldStartedBeforeTheDataDirectoryIsFoundIsNoted', 0, async () => harnessCase('FieldHarness/aFieldStartedBeforeTheDataDirectoryIsFoundIsNoted', async () => {
      const h = await KeyboardHarness.typing(new FakeField(inputMethodEngine.PATTERN_TEXT, inputMethodEngine.ENTER_KEY_TYPE_GO), new Map([[FIELD_INSPECTOR, true]]), undefined, true);
      const files = h.store().dataFiles;
      await h.until(() => files.list().includes(FIELD_INFO), 5000);
      const log = journalRead(Typing.voiceRoot() ?? '');
      h.close();
      expect(log.split('field: pattern=').length).assertEqual(2);
    }));
    // ⌫ back to a sum offers it again, as a digit typed would; with the cursor mid-number (10*2|5) the sum before it is
    // not the one written: nothing
    it('aSumOfferedAfterBackspaceNotMidNumber', 0, async () => harnessCase('FieldHarness/aSumOfferedAfterBackspaceNotMidNumber', async () => {
      const field = new FakeField();
      field.text = '3+3 ';
      field.start = field.end = 4;
      const h = await KeyboardHarness.typing(field);
      h.tap('backspace');
      h.settle();
      // the sum's length offered: what the bar shows is decided as it is drawn, which the harness does not
      const again = TOOLBAR.fold.sumLength();
      const next = new FakeField();
      next.text = '10*2 5';
      next.start = next.end = 5;
      h.switchField(next);
      h.tap('backspace');
      h.settle();
      const mid = TOOLBAR.fold.sumLength();
      const text = next.text;
      h.close();
      expect(again).assertEqual(3);
      expect(text).assertEqual('10*25');
      expect(mid).assertEqual(0);
    }));
    // a sum offered goes with the digit that made it, though the field told its cursor before the offer
    it('aSumGoesAsADeletionEndsIt', 0, async () => harnessCase('FieldHarness/aSumGoesAsADeletionEndsIt', async () => {
      const field = new FakeField();
      field.text = '2+3 ';
      field.start = field.end = 4;
      const h = await KeyboardHarness.typing(field);
      const offered: string[] = [];
      for (let i = 0; i < 4; i++) {
        h.tap('backspace');
        h.settle();
        offered.push(`${field.text}|${TOOLBAR.fold.sumLength()}`);
      }
      h.close();
      expect(offered.join(' ')).assertEqual('2+3|3 2+|0 2|0 |0');
    }));
    // a held ⌫ deletes on without the sum looked for at each step: once the finger lets go, where the cursor is then
    it('aHeldBackspaceLooksForTheSumOnce', 0, async () => harnessCase('FieldHarness/aHeldBackspaceLooksForTheSumOnce', async () => {
      const field = new FakeField();
      field.text = '1+'.repeat(100);
      field.start = field.end = field.text.length;
      const h = await KeyboardHarness.typing(field);
      const looks = (): number => field.reads.filter((n: number) => n === sumRead()).length;
      const before = looks();
      const whole = field.text.length;
      const f = h.press('backspace');
      for (let i = 0; i < 20; i++) {
        h.clock.advance(50);
        h.settle();
      }
      const held = looks() - before;
      const left = field.text.length;
      h.lift(f, 'backspace');
      const lifted = looks() - before;
      h.close();
      expect(left < whole - 2).assertTrue();
      expect(held).assertEqual(0);
      expect(lifted).assertEqual(1);
    }));
    // ⌫ down on the expanded page's side keys, another of them and a wide side's key tapped meanwhile: the sum waits for
    // the last finger
    it('aSumWaitsForTheLastFinger', 0, async () => harnessCase('FieldHarness/aSumWaitsForTheLastFinger', async () => {
      const field = new FakeField();
      field.text = '3+3 ';
      field.start = field.end = 4;
      const h = await KeyboardHarness.typing(field);
      const pressed = (down: Set<number>, key: number, n: number): void => {
        const act: TouchAct = { key: key, kind: 'pressed', x: 0, y: 0, n: n, text: '' };
        h.acts.pressedOn(down, act);
      };
      pressed(h.acts.sideDown, 1, 1);
      Typing.key('backspace');
      h.settle();
      const held: number[] = [];
      for (const other of [h.acts.sideDown, h.acts.wideDown]) {
        pressed(other, 2, 1);
        pressed(other, 2, 0);
        held.push(TOOLBAR.fold.sumLength());
      }
      pressed(h.acts.sideDown, 1, 0);
      const lifted = TOOLBAR.fold.sumLength();
      const text = field.text;
      h.close();
      expect(text).assertEqual('3+3');
      expect(held.join()).assertEqual('0,0');
      expect(lifted).assertEqual(3);
    }));
    // ClientCases' measured order: another input method switched to (inputStop), ours again (nothing), then a field
    // focused: the keyboard types into it as into a new process's
    it('awayAndBackTypesInTheNextField', 0, async () => harnessCase('FieldHarness/awayAndBackTypesInTheNextField', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('ni');
      IME_AWAY.forEach(() => ImeEvents.inputStop());
      h.settle();
      const next = new FakeField();
      h.switchField(next);
      h.type('nihao');
      h.tap('space');
      h.settle();
      const texts = `${first.text}|${next.text}`;
      h.close();
      expect(texts).assertEqual('|你好');
    }));
    // English put on for an ArkUI email field, told of before the field starts: the code of the field left goes into
    // neither
    // @Uat("KB-386")
    it('halfTypedThenAnEmailFieldIsDropped', 0, async () => harnessCase('FieldHarness/halfTypedThenAnEmailFieldIsDropped', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('wang');
      const email = new FakeField(inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED, 'EntryAbility');
      h.switchField(email);
      const seen = `${first.text}|${email.text}|${h.preedit()}|${Typing.shown.im}`;
      h.close();
      expect(seen).assertEqual('|||keyboard-us');
    }));
    // another field focused mid-word: what was typed is not carried into it
    it('switchFieldMidWord', 0, async () => harnessCase('FieldHarness/switchFieldMidWord', async () => {
      const first = new FakeField();
      const h = await KeyboardHarness.typing(first);
      h.type('ni');
      const next = new FakeField();
      h.switchField(next);
      h.type('women');
      h.tap('space');
      h.settle();
      const texts = `${first.text}|${next.text}`;
      h.close();
      expect(texts).assertEqual('|我们');
    }));
    // a browser's address bar or a web page's type=url field: 拼音 and 双拼 type Chinese there, as on Android; only
    // English's keys type themselves (no word offered, nothing corrected)
    // @Uat("KB-388")
    it('addressFieldsTypeChinese', 0, async () => harnessCase('FieldHarness/addressFieldsTypeChinese', async () => {
      const methods = new Map<string, preferences.ValueType>([
        ['input_methods', '["engine-pinyin","keyboard-us","engine-shuangpin"]']]);
      // the engine opens in a text field, as the address bar is reached from a page
      const h = await KeyboardHarness.typing(new FakeField(), methods);
      const url = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
      h.switchField(url);
      h.type('nihao');
      h.tap('space');
      h.settle();
      const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
      h.switchField(email);
      h.type('women');
      h.tap('space');
      h.settle();
      h.switchField(url);
      h.tap('lang');
      h.settle();
      h.type('helo');
      const english = Typing.shown.candidates.slice();
      h.tap('space');
      h.settle();
      h.tap('lang');
      h.settle();
      h.type('womf');
      h.tap('space');
      h.settle();
      // back to 拼音: half typed, the address keys put the letters in first, as on Android (PendingInputPolicy)
      h.tap('lang');
      h.settle();
      const keys = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
      h.switchField(keys);
      h.type('baidu');
      h.tap('domain');
      h.settle();
      h.type('ni');
      h.tap('slash');
      h.settle();
      // a password field types itself still: word hints told there too change nothing
      const password = new FakeField(inputMethodEngine.PATTERN_PASSWORD);
      h.switchField(password);
      h.type('nihao');
      const offered = Typing.shown.candidates.length;
      h.settle();
      const texts = `${url.text}|${email.text}|${keys.text}|${password.text}`;
      h.close();
      expect(english.length).assertEqual(0);
      expect(offered).assertEqual(0);
      expect(texts).assertEqual('你好helo 我们|我们|baidu.comni/|nihao');
    }));
    // half typed in a URL's or a web page's mail field, every key but a letter puts the letters in as typed and itself
    // as it is (PendingInputPolicy.typesAsIs): a digit picks nothing, _ is no ——, ? and = no full-width marks
    // @Uat("KB-387")
    it('addressFieldsTypeMarksAndDigitsAsTheyAre', 0, async () => harnessCase('FieldHarness/addressFieldsTypeMarksAndDigitsAsTheyAre',
      async () => {
        const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        const h = await KeyboardHarness.typing(email);
        h.type('zhang');
        Typing.key('_');
        h.settle();
        h.type('san');
        h.swipe('e', 0, -1.5);
        const url = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
        h.switchField(url);
        h.type('a');
        Typing.key('?');
        h.settle();
        h.type('q');
        Typing.key('keypad:Equal', '=');
        h.settle();
        h.type('ni');
        h.hold('q', 600);
        // a plain field is untouched: half-typed pinyin still goes in as its first candidate there
        const text = new FakeField();
        h.switchField(text);
        h.type('nihao');
        Typing.key('_');
        h.settle();
        const texts = `${email.text}|${url.text}|${text.text}`;
        h.close();
        expect(texts).assertEqual('zhang_san3|a?q=ni1|你好——');
      }));
    // 双拼's ; is a letter only where the scheme types a final on it (微软, SemicolonKey); 小鹤's ; is a mark like _
    // @Uat("KB-387")
    it('addressFieldsSemicolonByScheme', 0, async () => harnessCase('FieldHarness/addressFieldsSemicolonByScheme',
      async () => {
        const methods = new Map<string, preferences.ValueType>([
          ['input_methods', '["engine-pinyin","keyboard-us","engine-shuangpin"]']]);
        const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        const h = await KeyboardHarness.typing(email, methods);
        Typing.chooseMethod('engine-shuangpin');
        h.settle();
        const im = Typing.shown.im;
        h.type('nihc');
        Typing.key(';');
        h.settle();
        h.close();
        expect(im).assertEqual('engine-shuangpin');
        expect(email.text).assertEqual('nihc;');
      }));
    // @Uat("KB-387")
    it('addressFieldsMsSemicolonTypes', 0, async () => harnessCase('FieldHarness/addressFieldsMsSemicolonTypes',
      async () => {
        const settings = new Map<string, preferences.ValueType>([
          ['input_methods', '["engine-pinyin","keyboard-us","engine-shuangpin"]'], ['engine/ShuangpinProfile', 'MS']]);
        const email = new FakeField(inputMethodEngine.PATTERN_EMAIL);
        const h = await KeyboardHarness.typing(email, settings);
        Typing.chooseMethod('engine-shuangpin');
        h.settle();
        h.type('x');
        Typing.key(';');
        h.settle();
        const offered = Typing.shown.candidates.length;
        const text = email.text;
        h.close();
        expect(Typing.shown.scheme).assertEqual('MS');
        expect(text).assertEqual('');
        expect(offered > 0).assertTrue();
      }));
    // a table and 笔画 read their own keys alone there (二笔's marks, 仓颉's and the strokes' wildcard *): another mark, or
    // a digit, puts the letters in as typed and itself after them
    // @Uat("KB-387")
    it('addressFieldsTablesMarks', 0, async () => harnessCase('FieldHarness/addressFieldsTablesMarks', async () => {
      const h = await KeyboardHarness.typing(new FakeField(), new Map<string, preferences.ValueType>([
        ['input_methods', '["engine-pinyin","engine-wubi","engine-erbi","engine-cangjie","engine-stroke"]']]));
      const wrong: string[] = [];
      // [why, input method, letters, the key after them, the field's text with + where the code goes on by that key]
      const rows: [string, string, string, string, string][] = [
        ['五笔 has no mark among its keys', 'engine-wubi', 'gg', '-', 'gg-'],
        ['a digit picks no candidate in an address', 'engine-wubi', 'gg', '1', 'gg1'],
        ['二笔 writes codes with ;', 'engine-erbi', 's', ';', '+'],
        ['* is 二笔\'s wildcard', 'engine-erbi', 's', '*', '+'],
        ['- is no key of 二笔\'s', 'engine-erbi', 's', '-', 's-'],
        ['* is 仓颉\'s wildcard', 'engine-cangjie', 'a', '*', '+'],
        ['- is no stroke; the strokes go in as drawn', 'engine-stroke', 'hs', '-', '一丨-'],
        ['* is the strokes\' wildcard', 'engine-stroke', 'hs', '*', '+']
      ];
      // one keyboard for all, whose opening takes seconds
      for (const r of rows) {
        let got = '';
        try {
          const url = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
          h.switchField(url);
          Typing.chooseMethod(r[1]);
          h.settle();
          for (const c of r[2]) {
            Typing.key(c);
            h.settle();
          }
          got = keyAfterACode(h, url, r[3]);
        } catch (e) {
          got = (e as Error).message;
        } finally {
          // its code ends with its field, none left to the next row
          ImeEvents.inputStop();
          h.settle();
        }
        if (got !== r[4]) {
          wrong.push(`${r[0]} (${r[1]} ${r[2]} ${r[3]}): ${got}`);
        }
      }
      h.close();
      expect(wrong.join('\n')).assertEqual('');
    }));
    // a setting changed in the app has the table opened anew at the field's first code: its marks are its keys there too
    // @Uat("KB-387")
    it('addressFieldsTablesMarksAfterASettingChanged', 0, async () =>
      harnessCase('FieldHarness/addressFieldsTablesMarksAfterASettingChanged', async () => {
        const h = await KeyboardHarness.typing(new FakeField(), new Map<string, preferences.ValueType>([
          ['input_methods', '["engine-pinyin","engine-erbi"]']]));
        Typing.chooseMethod('engine-erbi');
        h.settle();
        await h.put(storedAs(WUBI_VERSION), '98');
        const url = new FakeField(inputMethodEngine.PATTERN_URI, inputMethodEngine.ENTER_KEY_TYPE_GO);
        h.switchField(url);
        Typing.key('s');
        h.settle();
        const im = Typing.shown.im;
        const got = keyAfterACode(h, url, ';');
        h.close();
        expect(im).assertEqual('engine-erbi');
        expect(got).assertEqual('+');
      }));
    // ArkUI's email field drops Chinese put in: it starts in English, 中/英 still goes to 拼音; a web page's email field
    // (no ability told) keeps the input method, and the next field is back on 拼音
    // @Uat("KB-386")
    it('arkUiEmailStartsInEnglish', 0, async () => harnessCase('FieldHarness/arkUiEmailStartsInEnglish', async () => {
      const h = await KeyboardHarness.typing(new FakeField());
      const ims: string[] = [];
      const email = new FakeField(inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED,
        'EntryAbility');
      h.switchField(email);
      ims.push(Typing.shown.im);
      h.type('ab');
      h.tap('lang');
      h.settle();
      ims.push(Typing.shown.im);
      h.type('nihao');
      h.tap('space');
      h.settle();
      h.switchField(new FakeField(inputMethodEngine.PATTERN_EMAIL));
      ims.push(Typing.shown.im);
      h.switchField(new FakeField(inputMethodEngine.PATTERN_EMAIL, inputMethodEngine.ENTER_KEY_TYPE_UNSPECIFIED,
        'EntryAbility'));
      ims.push(Typing.shown.im);
      const text = new FakeField();
      h.switchField(text);
      ims.push(Typing.shown.im);
      h.type('women');
      h.tap('space');
      h.settle();
      const seen = `${ims.join(',')}|${email.text}|${text.text}`;
      h.close();
      expect(seen).assertEqual('keyboard-us,engine-pinyin,engine-pinyin,keyboard-us,engine-pinyin|ab你好|我们');
    }));
  });
}
